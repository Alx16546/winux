from pathlib import Path

import pytest

from winux.config import (
    PRESETS,
    WinuxConfig,
    export_profile,
    get_preset_config,
    import_profile,
    load_config,
    save_config,
)


def test_default_config_round_trip(tmp_path: Path) -> None:
    cfg = WinuxConfig()
    cfg.shutdown_fx.black_hole_palette = "cosmic_violet"
    cfg.taskbar.floating_dock = True
    cfg.taskbar.dock_margin_percent = 18
    cfg.top_bar.enabled = True
    cfg.linux_details.winuxfetch_enabled = True

    out = tmp_path / "config.json"
    save_config(cfg, out)
    loaded = load_config(out)

    assert loaded.to_dict() == cfg.to_dict()


def test_clamping_and_invalid_values() -> None:
    dirty = {
        "active_preset": "",
        "shutdown_fx": {
            "animation": "unknown_fx",
            "black_hole_palette": "neon_banana",
            "duration_seconds": 99.0,
            "intensity": -2.0,
            "origin": "mars",
            "play_sound": "no",
        },
        "taskbar": {
            "style": "invisible_magic",
            "color": "not-a-color",
            "opacity": 999,
            "dock_margin_percent": -10,
            "dock_corner_radius": 999,
        },
        "top_bar": {"height": 5, "opacity": 12},
        "linux_details": {"inactive_window_opacity": 15, "tiling_gap": 100},
    }
    cfg = WinuxConfig.from_dict(dirty)
    assert cfg.active_preset == "custom"
    assert cfg.shutdown_fx.animation == "black_hole"
    assert cfg.shutdown_fx.black_hole_palette == "interstellar"
    assert cfg.shutdown_fx.duration_seconds == 6.0
    assert cfg.shutdown_fx.intensity == 0.5
    assert cfg.shutdown_fx.origin == "center"
    assert cfg.shutdown_fx.play_sound is False
    assert cfg.taskbar.style == "acrylic"
    assert cfg.taskbar.color == "#11111b"
    assert cfg.taskbar.opacity == 255
    assert cfg.taskbar.dock_margin_percent == 0
    assert cfg.taskbar.dock_corner_radius == 28
    assert cfg.top_bar.height == 28
    assert cfg.top_bar.opacity == 60
    assert cfg.linux_details.inactive_window_opacity == 70
    assert cfg.linux_details.tiling_gap == 28


def test_all_presets_valid_and_cloneable() -> None:
    expected = {
        "windows_classic",
        "cosmic_black_hole",
        "hyprland_neon",
        "arch_minimal",
        "retro_crt",
    }
    assert set(PRESETS.keys()) == expected
    for key in expected:
        cfg = get_preset_config(key)
        assert cfg.active_preset == key
        assert cfg.to_dict() == WinuxConfig.from_dict(cfg.to_dict()).to_dict()
        # Mutating clone must not mutate global preset
        cfg.taskbar.opacity = 1
        assert PRESETS[key].config.taskbar.opacity != 1 or key == "windows_classic"


def test_export_import_profile(tmp_path: Path) -> None:
    cfg = get_preset_config("hyprland_neon")
    p = tmp_path / "profile.json"
    export_profile(cfg, p)
    imported = import_profile(p)
    assert imported.active_preset == "hyprland_neon"
    assert imported.linux_details.hyprland_borders_enabled is True
    assert imported.top_bar.style == "islands"


def test_import_rejects_non_object(tmp_path: Path) -> None:
    bad = tmp_path / "bad.json"
    bad.write_text("[1, 2, 3]", encoding="utf-8")
    with pytest.raises(ValueError):
        import_profile(bad)


def test_load_missing_or_corrupt_returns_default(tmp_path: Path) -> None:
    missing = tmp_path / "nope.json"
    assert load_config(missing).shutdown_fx.animation == "black_hole"

    corrupt = tmp_path / "corrupt.json"
    corrupt.write_text("{broken json", encoding="utf-8")
    assert load_config(corrupt).shutdown_fx.animation == "black_hole"
