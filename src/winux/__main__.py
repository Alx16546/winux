from __future__ import annotations

import argparse
import signal
import sys

from PySide6.QtWidgets import QApplication

from winux.config import VALID_ANIMATIONS
from winux.core.controller import WinuxController
from winux.platform import PowerAction, create_backend


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="winux",
        description="Winux: personalización para Windows con detalles opcionales de Linux.",
    )
    parser.add_argument(
        "--preview",
        choices=VALID_ANIMATIONS,
        help="Reproduce directamente una animación de apagado en modo vista previa segura.",
    )
    parser.add_argument(
        "--power-menu",
        action="store_true",
        help="Abre directamente el Menú de Energía Winux.",
    )
    parser.add_argument(
        "--minimized",
        action="store_true",
        help="Inicia Winux minimizado en la bandeja del sistema.",
    )
    parser.add_argument(
        "--restore",
        action="store_true",
        help="Restaura la barra de tareas y efectos de ventana originales de Windows y sale.",
    )
    parser.add_argument(
        "--simulate",
        action="store_true",
        help="Fuerza el backend simulado (útil para pruebas seguras).",
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    backend = create_backend(force_simulate=args.simulate)

    if args.restore:
        backend.restore_taskbar()
        backend.restore_window_effects()
        print("Winux: barra de tareas y efectos de ventana restaurados.")
        return 0

    app = QApplication(sys.argv if argv is None else ["winux", *argv])
    app.setApplicationName("Winux")
    app.setQuitOnLastWindowClosed(False)

    signal.signal(signal.SIGINT, lambda *_: app.quit())

    if args.preview:
        ctrl = WinuxController(app, backend=backend, enable_tray=False)
        ctrl.run_power_sequence(PowerAction.PREVIEW, args.preview, quit_when_done=True)
        return app.exec()

    if args.power_menu:
        ctrl = WinuxController(app, backend=backend, enable_tray=False)
        ctrl.power_menu.action_selected.disconnect()
        ctrl.power_menu.action_selected.connect(
            lambda act, anim: ctrl.run_power_sequence(act, anim, quit_when_done=True)
        )
        ctrl.open_power_menu()
        return app.exec()

    ctrl = WinuxController(app, backend=backend, enable_tray=True)
    app.aboutToQuit.connect(ctrl.cleanup_on_exit)
    ctrl.start(minimized=args.minimized or ctrl.config.system.start_minimized)
    return app.exec()


if __name__ == "__main__":
    raise SystemExit(main())
