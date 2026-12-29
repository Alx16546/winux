from pathlib import Path

import pytest
from PySide6.QtWidgets import QApplication

from winux.core.controller import WinuxController
from winux.platform.base import PowerAction
from winux.platform.simulated_backend import SimulatedBackend
from winux.ui.rofi_launcher import safe_eval_math


@pytest.fixture(scope="module")
def qapp():
    app = QApplication.instance() or QApplication([])
    yield app


def test_rofi_safe_calculator() -> None:
    assert safe_eval_math("6 * 7") == 42
    assert safe_eval_math("(10 + 5) / 3") == 5
    assert safe_eval_math("2 ** 8") == 256
    assert safe_eval_math("__import__('os').system('ls')") is None
    assert safe_eval_math("2 ** 999999") is None


def test_controller_and_all_ui_components(qapp, tmp_path: Path) -> None:
    backend = SimulatedBackend()
    ctrl = WinuxController(
        qapp,
        backend=backend,
        config_path=tmp_path / "winux.json",
        enable_tray=False,
    )
    ctrl.start(minimized=False)
    assert ctrl.control_center is not None

    # Walk all 6 control center pages
    for idx in range(6):
        ctrl.control_center.switch_page(idx)

    # Apply preset and verify backend + overlays updated
    ctrl.apply_preset("hyprland_neon")
    assert ctrl.config.top_bar.enabled is True
    assert ctrl.config.linux_details.winuxfetch_enabled is True
    assert backend.state.borders_enabled is True
    assert backend.state.picom_enabled is True
    assert backend.state.last_taskbar_config is not None

    # Rofi queries
    calc = ctrl.rofi.query_items("= 12 * 4")
    assert calc and "48" in calc[0].label
    cmds = ctrl.rofi.query_items(":agujero")
    assert cmds and cmds[0].payload == "preview:black_hole"
    apps = ctrl.rofi.query_items("term")
    assert any("Terminal" in a.label for a in apps)

    # Power menu & safe preview overlay
    ctrl.open_power_menu()
    ctrl.power_menu.hide()

    # Rofi command triggers config show
    ctrl._handle_rofi_command("toggle_topbar")
    assert ctrl.config.top_bar.enabled is False

    # Restore all defaults
    ctrl.restore_all_windows_defaults()
    assert backend.state.restored_taskbar_count >= 1
    assert backend.state.restored_effects_count >= 1
    assert backend.state.power_actions == []

    # Simulated power action records without touching OS
    backend.execute_power_action(PowerAction.PREVIEW)
    assert backend.state.power_actions == [PowerAction.PREVIEW]

    ctrl.cleanup_on_exit()
    ctrl.control_center.close()
    ctrl.top_bar.close()
    ctrl.winuxfetch.close()
    ctrl.rofi.close()
    ctrl.power_menu.close()
