from __future__ import annotations

import ast
import operator
import subprocess
from dataclasses import dataclass

from PySide6.QtCore import Qt, Signal
from PySide6.QtGui import QColor, QGuiApplication, QKeyEvent, QPainter, QPen
from PySide6.QtWidgets import (
    QLineEdit,
    QListWidget,
    QListWidgetItem,
    QVBoxLayout,
    QWidget,
)

from winux.platform.base import AppEntry, PlatformBackend

SAFE_OPS = {
    ast.Add: operator.add,
    ast.Sub: operator.sub,
    ast.Mult: operator.mul,
    ast.Div: operator.truediv,
    ast.FloorDiv: operator.floordiv,
    ast.Mod: operator.mod,
    ast.Pow: operator.pow,
    ast.USub: operator.neg,
    ast.UAdd: operator.pos,
}


def safe_eval_math(expr: str) -> float | int | None:
    """Safely evaluate basic arithmetic expressions without eval()."""
    try:
        tree = ast.parse(expr.strip(), mode="eval")
    except SyntaxError:
        return None

    def _eval(node):
        if isinstance(node, ast.Expression):
            return _eval(node.body)
        if isinstance(node, ast.Constant) and isinstance(node.value, (int, float)):
            return node.value
        if isinstance(node, ast.BinOp) and type(node.op) in SAFE_OPS:
            left = _eval(node.left)
            right = _eval(node.right)
            if isinstance(node.op, ast.Pow) and abs(right) > 100:
                raise ValueError("Exponente demasiado grande")
            return SAFE_OPS[type(node.op)](left, right)
        if isinstance(node, ast.UnaryOp) and type(node.op) in SAFE_OPS:
            return SAFE_OPS[type(node.op)](_eval(node.operand))
        raise ValueError("Expresión no permitida")

    try:
        result = _eval(tree)
        if isinstance(result, float) and result.is_integer():
            return int(result)
        return round(result, 6) if isinstance(result, float) else result
    except Exception:
        return None


@dataclass(frozen=True)
class _LauncherItem:
    kind: str  # 'app' | 'command' | 'calc' | 'shell'
    label: str
    sub: str
    payload: str


BUILTIN_COMMANDS: list[tuple[str, str, str]] = [
    (":agujero", "Probar animación Agujero Negro", "preview:black_hole"),
    (":systemd", "Probar apagado Systemd Linux", "preview:systemd_linux"),
    (":crt", "Probar apagado TV CRT Retro", "preview:crt_tv"),
    (":matrix", "Probar animación Matrix", "preview:matrix_dissolve"),
    (":glitch", "Probar animación Glitch Cyber", "preview:glitch_vortex"),
    (":apagar", "Abrir menú de apagado Winux", "power_menu"),
    (":reiniciar", "Reiniciar con animación", "power:restart"),
    (":bloquear", "Bloquear sesión", "power:lock"),
    (":config", "Abrir Centro de Control Winux", "open_config"),
    (":barra", "Alternar Barra Linux superior", "toggle_topbar"),
    (":restaurar", "Restaurar barra original de Windows", "restore_taskbar"),
]


class RofiLauncher(QWidget):
    """Floating Linux Rofi/Wofi-inspired quick launcher with fuzzy search, calc, and commands."""

    command_triggered = Signal(str)

    def __init__(
        self,
        backend: PlatformBackend,
        accent_color: str = "#7c5cff",
        parent: QWidget | None = None,
    ) -> None:
        super().__init__(parent)
        self._backend = backend
        self._accent = accent_color
        self._apps: list[AppEntry] = backend.list_installed_apps()

        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setFixedSize(640, 420)

        layout = QVBoxLayout(self)
        layout.setContentsMargins(20, 20, 20, 20)
        layout.setSpacing(12)

        self._input = QLineEdit()
        self._input.setPlaceholderText(
            "Buscar app, '= 24*7' calculadora, '> cmd' terminal o ':agujero'..."
        )
        self._input.setFixedHeight(44)
        self._input.textChanged.connect(self._rebuild_list)
        self._input.installEventFilter(self)
        layout.addWidget(self._input)

        self._list = QListWidget()
        self._list.setVerticalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAsNeeded)
        self._list.itemActivated.connect(self._activate_item)
        layout.addWidget(self._list, 1)

        self.set_accent_color(accent_color)
        self._rebuild_list("")

    def set_accent_color(self, accent_color: str) -> None:
        self._accent = accent_color
        acc = QColor(accent_color)
        self._input.setStyleSheet(
            f"QLineEdit {{ background-color: rgba(24, 28, 46, 240); "
            f"border: 1.5px solid rgba({acc.red()}, {acc.green()}, {acc.blue()}, 170); "
            f"border-radius: 12px; padding: 8px 14px; font-size: 15px; color: #f8fafc; }}"
        )
        self._list.setStyleSheet(
            f"QListWidget {{ background-color: transparent; border: none; outline: none; }}"
            f"QListWidget::item {{ padding: 10px 12px; border-radius: 10px; color: #e2e8f0; margin-bottom: 3px; }}"
            f"QListWidget::item:selected {{ background-color: rgba({acc.red()}, {acc.green()}, {acc.blue()}, 115); color: #ffffff; }}"
            f"QListWidget::item:hover {{ background-color: rgba(255,255,255,20); }}"
        )

    def show_centered(self) -> None:
        self._apps = self._backend.list_installed_apps()
        screen = QGuiApplication.primaryScreen()
        if screen is not None:
            geom = screen.availableGeometry()
            x = geom.x() + (geom.width() - self.width()) // 2
            y = geom.y() + int(geom.height() * 0.22)
            self.move(x, y)
        self._input.clear()
        self._rebuild_list("")
        self.show()
        self.raise_()
        self.activateWindow()
        self._input.setFocus()

    def _fuzzy_match(self, query: str, text: str) -> bool:
        q = query.lower()
        t = text.lower()
        if q in t:
            return True
        pos = 0
        for ch in q:
            idx = t.find(ch, pos)
            if idx == -1:
                return False
            pos = idx + 1
        return True

    def query_items(self, text: str) -> list[_LauncherItem]:
        raw = text.strip()
        items: list[_LauncherItem] = []

        if raw.startswith("="):
            expr = raw[1:].strip()
            result = safe_eval_math(expr) if expr else None
            if result is not None:
                items.append(
                    _LauncherItem("calc", f"= {result}", f"Resultado de {expr}", str(result))
                )
            else:
                items.append(
                    _LauncherItem("calc", "Calculadora rápida", "Escribe una operación como = 12 * 8", "")
                )
            return items

        if raw.startswith(">"):
            cmd = raw[1:].strip()
            if cmd:
                items.append(
                    _LauncherItem("shell", f"Ejecutar: {cmd}", "Lanzar comando en consola", cmd)
                )
            else:
                items.append(
                    _LauncherItem("shell", "Ejecutar comando", "Ejemplo: > ping 1.1.1.1", "")
                )
            return items

        # Built-in Winux commands
        if not raw or raw.startswith(":"):
            for cmd, desc, payload in BUILTIN_COMMANDS:
                if not raw or raw.lower() in cmd.lower() or raw.lstrip(":").lower() in desc.lower():
                    items.append(_LauncherItem("command", f"{cmd}   —   {desc}", "Comando Winux", payload))
            if raw.startswith(":"):
                return items

        # Installed apps
        for app in self._apps:
            if not raw or self._fuzzy_match(raw, f"{app.name} {app.category}"):
                items.append(_LauncherItem("app", f"{app.name}", app.category, app.target))

        return items[:28]

    def _rebuild_list(self, text: str) -> None:
        self._list.clear()
        for entry in self.query_items(text):
            tag = {
                "app": "▣",
                "command": "✦",
                "calc": "∑",
                "shell": "❯",
            }.get(entry.kind, "•")
            item = QListWidgetItem(f"{tag}   {entry.label}   ({entry.sub})")
            item.setData(Qt.ItemDataRole.UserRole, entry)
            self._list.addItem(item)
        if self._list.count() > 0:
            self._list.setCurrentRow(0)

    def _activate_item(self, item: QListWidgetItem | None) -> None:
        if item is None:
            return
        entry = item.data(Qt.ItemDataRole.UserRole)
        if not isinstance(entry, _LauncherItem) or not entry.payload:
            return
        self.hide()
        if entry.kind == "app":
            self._backend.launch_app(entry.payload)
        elif entry.kind == "command":
            self.command_triggered.emit(entry.payload)
        elif entry.kind == "calc":
            QGuiApplication.clipboard().setText(entry.payload)
        elif entry.kind == "shell":
            try:
                subprocess.Popen(entry.payload, shell=True)
            except OSError:
                pass

    def eventFilter(self, obj, event) -> bool:
        if obj is self._input and event.type() == event.Type.KeyPress:
            key = event.key()
            if key == Qt.Key.Key_Down:
                row = self._list.currentRow()
                if row + 1 < self._list.count():
                    self._list.setCurrentRow(row + 1)
                return True
            if key == Qt.Key.Key_Up:
                row = self._list.currentRow()
                if row > 0:
                    self._list.setCurrentRow(row - 1)
                return True
            if key in (Qt.Key.Key_Return, Qt.Key.Key_Enter):
                self._activate_item(self._list.currentItem())
                return True
            if key == Qt.Key.Key_Escape:
                self.hide()
                return True
        return super().eventFilter(obj, event)

    def keyPressEvent(self, event: QKeyEvent) -> None:
        if event.key() == Qt.Key.Key_Escape:
            self.hide()
            return
        super().keyPressEvent(event)

    def paintEvent(self, event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        acc = QColor(self._accent)
        p.setBrush(QColor(13, 16, 27, 240))
        p.setPen(QPen(QColor(acc.red(), acc.green(), acc.blue(), 175), 1.8))
        p.drawRoundedRect(self.rect().adjusted(2, 2, -2, -2), 18, 18)
        p.end()
