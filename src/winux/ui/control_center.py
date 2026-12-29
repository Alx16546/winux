from __future__ import annotations

from pathlib import Path
from typing import Callable

from PySide6.QtCore import Qt
from PySide6.QtWidgets import (
    QComboBox,
    QDoubleSpinBox,
    QFileDialog,
    QFrame,
    QGridLayout,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QMainWindow,
    QMessageBox,
    QPushButton,
    QScrollArea,
    QSlider,
    QSpinBox,
    QStackedWidget,
    QVBoxLayout,
    QWidget,
)

from winux.config import PRESETS, WinuxConfig
from winux.ui.theme import build_stylesheet
from winux.ui.tray import build_winux_icon
from winux.ui.widgets import (
    ColorSwatchButton,
    PresetCard,
    SettingCard,
    TaskbarPreviewWidget,
    ToggleSwitch,
)


def _scroll_page() -> tuple[QScrollArea, QVBoxLayout]:
    scroll = QScrollArea()
    scroll.setWidgetResizable(True)
    scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
    scroll.setFrameShape(QFrame.Shape.NoFrame)
    inner = QWidget()
    layout = QVBoxLayout(inner)
    layout.setContentsMargins(24, 22, 24, 28)
    layout.setSpacing(12)
    scroll.setWidget(inner)
    return scroll, layout


def _page_header(title: str, subtitle: str) -> QVBoxLayout:
    box = QVBoxLayout()
    box.setSpacing(3)
    t = QLabel(title)
    t.setObjectName("pageTitle")
    s = QLabel(subtitle)
    s.setObjectName("pageSubtitle")
    s.setWordWrap(True)
    box.addWidget(t)
    box.addWidget(s)
    box.addSpacing(6)
    return box


def _section(text: str) -> QLabel:
    lbl = QLabel(text)
    lbl.setObjectName("sectionLabel")
    lbl.setContentsMargins(2, 8, 0, 2)
    return lbl


def _slider_row(
    low: int, high: int, value: int, suffix: str, on_change: Callable[[int], None]
) -> tuple[QWidget, QSlider, QLabel]:
    wrap = QWidget()
    row = QHBoxLayout(wrap)
    row.setContentsMargins(0, 0, 0, 0)
    row.setSpacing(10)
    slider = QSlider(Qt.Orientation.Horizontal)
    slider.setRange(low, high)
    slider.setValue(value)
    slider.setFixedWidth(160)
    val_lbl = QLabel(f"{value}{suffix}")
    val_lbl.setMinimumWidth(46)
    val_lbl.setAlignment(Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter)
    slider.valueChanged.connect(lambda v: (val_lbl.setText(f"{v}{suffix}"), on_change(v)))
    row.addWidget(slider)
    row.addWidget(val_lbl)
    return wrap, slider, val_lbl


class ControlCenterWindow(QMainWindow):
    """Main Winux customization studio with 6 modern Spanish navigation pages."""

    def __init__(self, controller, parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self._ctrl = controller
        self._preset_cards: dict[str, PresetCard] = {}
        self._toggles: list[ToggleSwitch] = []
        self._loading = False

        self.setWindowTitle("Winux — Centro de Control")
        self.setWindowIcon(build_winux_icon(64))
        self.resize(1100, 720)
        self.setMinimumSize(900, 600)

        root = QWidget()
        root.setObjectName("rootWindow")
        self.setCentralWidget(root)
        main_row = QHBoxLayout(root)
        main_row.setContentsMargins(0, 0, 0, 0)
        main_row.setSpacing(0)

        # Sidebar
        sidebar = QFrame()
        sidebar.setObjectName("sidebar")
        sidebar.setFixedWidth(232)
        side_col = QVBoxLayout(sidebar)
        side_col.setContentsMargins(16, 20, 16, 16)
        side_col.setSpacing(6)

        brand = QLabel("❖ Winux")
        brand.setObjectName("brandTitle")
        brand_sub = QLabel("Windows + detalles de Linux")
        brand_sub.setObjectName("brandSubtitle")
        side_col.addWidget(brand)
        side_col.addWidget(brand_sub)
        side_col.addSpacing(14)

        self._nav_buttons: list[QPushButton] = []
        nav_items = [
            "✦  Inicio y Perfiles",
            "◐  Apagado FX",
            "▬  Barra de Tareas",
            "▀  Barra Linux",
            "⌨  Detalles Linux",
            "⚙  Sistema y Atajos",
        ]
        for idx, text in enumerate(nav_items):
            btn = QPushButton(text)
            btn.setObjectName("navBtn")
            btn.setCheckable(True)
            btn.setCursor(Qt.CursorShape.PointingHandCursor)
            btn.clicked.connect(lambda _c=False, i=idx: self.switch_page(i))
            self._nav_buttons.append(btn)
            side_col.addWidget(btn)

        side_col.addStretch(1)

        # Bottom quick actions in sidebar
        quick_bh = QPushButton("Probar Agujero Negro")
        quick_bh.setObjectName("primaryBtn")
        quick_bh.setCursor(Qt.CursorShape.PointingHandCursor)
        quick_bh.clicked.connect(lambda: self._ctrl.preview_animation("black_hole"))
        side_col.addWidget(quick_bh)

        quick_pwr = QPushButton("Menú de Energía")
        quick_pwr.setCursor(Qt.CursorShape.PointingHandCursor)
        quick_pwr.clicked.connect(self._ctrl.open_power_menu)
        side_col.addWidget(quick_pwr)

        status_pill = QLabel(self._ctrl.backend.platform_summary)
        status_pill.setObjectName("statusPill")
        status_pill.setAlignment(Qt.AlignmentFlag.AlignCenter)
        side_col.addSpacing(4)
        side_col.addWidget(status_pill)

        main_row.addWidget(sidebar)

        # Stacked content area
        self._stack = QStackedWidget()
        main_row.addWidget(self._stack, 1)

        self._build_home_page()
        self._build_shutdown_page()
        self._build_taskbar_page()
        self._build_topbar_page()
        self._build_linux_page()
        self._build_system_page()

        self.apply_theme(self._ctrl.config.system.accent_color)
        self.sync_from_config(self._ctrl.config)
        self.switch_page(0)

    def _track_toggle(self, checked: bool, on_change: Callable[[bool], None]) -> ToggleSwitch:
        sw = ToggleSwitch(checked, self._ctrl.config.system.accent_color)
        sw.toggled.connect(lambda v: (not self._loading) and on_change(v))
        self._toggles.append(sw)
        return sw

    def switch_page(self, index: int) -> None:
        self._stack.setCurrentIndex(index)
        for i, btn in enumerate(self._nav_buttons):
            btn.setChecked(i == index)

    def apply_theme(self, accent_color: str) -> None:
        self.setStyleSheet(build_stylesheet(accent_color))
        for sw in self._toggles:
            sw.set_accent_color(accent_color)

    # ---------------- Page 0: Home & Presets ----------------
    def _build_home_page(self) -> None:
        scroll, col = _scroll_page()
        col.addLayout(
            _page_header(
                "Bienvenido a Winux",
                "Personaliza Windows a tu gusto con efectos cinematográficos al apagar y detalles opcionales de Linux.",
            )
        )

        # Hero card
        hero = QFrame()
        hero.setObjectName("heroCard")
        hl = QHBoxLayout(hero)
        hl.setContentsMargins(20, 18, 20, 18)
        hl.setSpacing(16)
        ht = QVBoxLayout()
        ht.setSpacing(4)
        h_title = QLabel("Apagado con Agujero Negro y Control Total")
        h_title.setStyleSheet("font-size: 16px; font-weight: 700; color: #f8fafc; background: transparent;")
        h_desc = QLabel(
            "Convierte tu escritorio en una singularidad tipo Gargantúa al apagar, "
            "diseña tu barra de tareas acrílica o dock flotante, y activa extras Linux solo cuando los quieras."
        )
        h_desc.setWordWrap(True)
        h_desc.setStyleSheet("font-size: 12px; color: #cbd5e1; background: transparent;")
        ht.addWidget(h_title)
        ht.addWidget(h_desc)
        hl.addLayout(ht, 1)

        btn_col = QVBoxLayout()
        btn_col.setSpacing(8)
        b1 = QPushButton("▶  Probar Agujero Negro")
        b1.setObjectName("primaryBtn")
        b1.setCursor(Qt.CursorShape.PointingHandCursor)
        b1.clicked.connect(lambda: self._ctrl.preview_animation("black_hole"))
        b2 = QPushButton("⏻  Abrir Menú de Energía")
        b2.setCursor(Qt.CursorShape.PointingHandCursor)
        b2.clicked.connect(self._ctrl.open_power_menu)
        btn_col.addWidget(b1)
        btn_col.addWidget(b2)
        hl.addLayout(btn_col)
        col.addWidget(hero)

        col.addWidget(_section("Perfiles listos en 1 clic"))
        grid = QGridLayout()
        grid.setSpacing(10)
        for idx, (key, meta) in enumerate(PRESETS.items()):
            card = PresetCard(meta, active=(key == self._ctrl.config.active_preset))
            card.clicked.connect(lambda _c=False, k=key: self._ctrl.apply_preset(k))
            self._preset_cards[key] = card
            grid.addWidget(card, idx // 2, idx % 2)
        col.addLayout(grid)

        col.addWidget(_section("Acciones rápidas"))
        qa_row = QHBoxLayout()
        qa_row.setSpacing(10)
        b_rofi = QPushButton("⌘  Lanzador Rofi")
        b_rofi.clicked.connect(self._ctrl.toggle_rofi)
        b_lnk = QPushButton("★  Acceso directo Escritorio")
        b_lnk.clicked.connect(self._create_shortcut)
        b_restore = QPushButton("↺  Restaurar Windows")
        b_restore.setObjectName("dangerBtn")
        b_restore.clicked.connect(self._confirm_restore_all)
        qa_row.addWidget(b_rofi, 1)
        qa_row.addWidget(b_lnk, 1)
        qa_row.addWidget(b_restore, 1)
        col.addLayout(qa_row)
        col.addStretch(1)
        self._stack.addWidget(scroll)

    # ---------------- Page 1: Shutdown FX ----------------
    def _build_shutdown_page(self) -> None:
        scroll, col = _scroll_page()
        col.addLayout(
            _page_header(
                "Animaciones de Apagado",
                "Elige cómo se despide tu pantalla antes de apagar, reiniciar, suspender o bloquear.",
            )
        )

        self._fx_anim = QComboBox()
        for label, key in [
            ("Agujero Negro (Gargantúa)", "black_hole"),
            ("Systemd Linux TTY", "systemd_linux"),
            ("TV CRT Retro (Tubo)", "crt_tv"),
            ("Lluvia Matrix", "matrix_dissolve"),
            ("Glitch Cyber RGB", "glitch_vortex"),
        ]:
            self._fx_anim.addItem(label, key)
        self._fx_anim.currentIndexChanged.connect(
            lambda: self._update_cfg(lambda c: setattr(c.shutdown_fx, "animation", str(self._fx_anim.currentData())))
        )
        col.addWidget(
            SettingCard(
                "Animación principal",
                "Efecto que se reproduce a pantalla completa.",
                self._fx_anim,
            )
        )

        self._fx_palette = QComboBox()
        for label, key in [
            ("Interstellar (Dorado)", "interstellar"),
            ("Violeta Cósmico", "cosmic_violet"),
            ("Estrella Azul", "blue_star"),
            ("Carmesí", "crimson"),
        ]:
            self._fx_palette.addItem(label, key)
        self._fx_palette.currentIndexChanged.connect(
            lambda: self._update_cfg(
                lambda c: setattr(c.shutdown_fx, "black_hole_palette", str(self._fx_palette.currentData()))
            )
        )
        col.addWidget(
            SettingCard(
                "Paleta del Agujero Negro",
                "Color del disco de acreción y las chispas gravitacionales.",
                self._fx_palette,
            )
        )

        self._fx_origin = QComboBox()
        self._fx_origin.addItem("Centro de la pantalla", "center")
        self._fx_origin.addItem("Posición del cursor", "cursor")
        self._fx_origin.currentIndexChanged.connect(
            lambda: self._update_cfg(lambda c: setattr(c.shutdown_fx, "origin", str(self._fx_origin.currentData())))
        )
        col.addWidget(
            SettingCard(
                "Origen de la singularidad",
                "El agujero negro nace en el centro o donde tengas el ratón.",
                self._fx_origin,
            )
        )

        self._fx_dur = QDoubleSpinBox()
        self._fx_dur.setRange(1.5, 6.0)
        self._fx_dur.setSingleStep(0.2)
        self._fx_dur.setSuffix(" s")
        self._fx_dur.valueChanged.connect(
            lambda v: self._update_cfg(lambda c: setattr(c.shutdown_fx, "duration_seconds", float(v)))
        )
        col.addWidget(
            SettingCard(
                "Duración de la animación",
                "Tiempo total antes de ejecutar la acción de energía.",
                self._fx_dur,
            )
        )

        int_wrap, self._fx_int_slider, self._fx_int_lbl = _slider_row(
            50,
            200,
            120,
            "%",
            lambda v: self._update_cfg(lambda c: setattr(c.shutdown_fx, "intensity", v / 100.0)),
        )
        col.addWidget(
            SettingCard(
                "Intensidad del remolino",
                "Controla la fuerza de succión y distorsión gravitacional.",
                int_wrap,
            )
        )

        self._fx_sound = self._track_toggle(
            True, lambda v: self._update_cfg(lambda c: setattr(c.shutdown_fx, "play_sound", v))
        )
        col.addWidget(
            SettingCard(
                "Sonido cinematográfico sintetizado",
                "Sub-grave gravitacional (Agujero Negro) o chasquido CRT al apagar.",
                self._fx_sound,
            )
        )

        self._fx_distro = QComboBox()
        for d in ("Arch Linux", "Winux OS", "Ubuntu 24.04", "Fedora Workstation", "Debian GNU/Linux"):
            self._fx_distro.addItem(d, d)
        self._fx_distro.currentIndexChanged.connect(
            lambda: self._update_cfg(
                lambda c: setattr(c.shutdown_fx, "systemd_distro", str(self._fx_distro.currentData()))
            )
        )
        col.addWidget(
            SettingCard(
                "Distribución en modo Systemd TTY",
                "Encabezado que aparece en la consola de apagado estilo Linux.",
                self._fx_distro,
            )
        )

        self._fx_intercept = self._track_toggle(
            False,
            lambda v: self._update_cfg(lambda c: setattr(c.shutdown_fx, "intercept_windows_shutdown", v)),
        )
        col.addWidget(
            SettingCard(
                "Escuchar cierre nativo de Windows (experimental)",
                "Usa el Menú de Energía Winux (Ctrl+Alt+P) o acceso directo para la experiencia completa sin interrupciones.",
                self._fx_intercept,
            )
        )

        col.addWidget(_section("Probar ahora (seguro — no apaga tu equipo)"))
        row = QHBoxLayout()
        row.setSpacing(8)
        for label, key in [
            ("Agujero Negro", "black_hole"),
            ("Systemd Linux", "systemd_linux"),
            ("TV CRT", "crt_tv"),
            ("Matrix", "matrix_dissolve"),
            ("Glitch", "glitch_vortex"),
        ]:
            btn = QPushButton(f"▶ {label}")
            if key == "black_hole":
                btn.setObjectName("primaryBtn")
            btn.clicked.connect(lambda _c=False, k=key: self._ctrl.preview_animation(k))
            row.addWidget(btn)
        col.addLayout(row)
        col.addStretch(1)
        self._stack.addWidget(scroll)

    # ---------------- Page 2: Taskbar ----------------
    def _build_taskbar_page(self) -> None:
        scroll, col = _scroll_page()
        col.addLayout(
            _page_header(
                "Barra de Tareas de Windows",
                "Modifica transparencia, color, dock flotante, alineación y visibilidad con vista previa en vivo.",
            )
        )

        self._tb_preview = TaskbarPreviewWidget(self._ctrl.config.taskbar)
        col.addWidget(self._tb_preview)

        self._tb_enabled = self._track_toggle(
            True, lambda v: self._update_taskbar(lambda tb: setattr(tb, "enabled", v))
        )
        col.addWidget(
            SettingCard(
                "Activar personalización de barra",
                "Aplica los estilos en vivo sobre Shell_TrayWnd (Windows 10/11).",
                self._tb_enabled,
            )
        )

        self._tb_style = QComboBox()
        for label, key in [
            ("Acrílico (Translúcido moderno)", "acrylic"),
            ("Desenfoque (Blur)", "blur"),
            ("Transparente total", "transparent"),
            ("Color sólido", "solid"),
            ("Ocultar barra de tareas", "hidden"),
            ("Windows por defecto", "default"),
        ]:
            self._tb_style.addItem(label, key)
        self._tb_style.currentIndexChanged.connect(
            lambda: self._update_taskbar(lambda tb: setattr(tb, "style", str(self._tb_style.currentData())))
        )
        col.addWidget(SettingCard("Estilo de fondo", "Cambia el material de composición DWM.", self._tb_style))

        self._tb_color = ColorSwatchButton(self._ctrl.config.taskbar.color)
        self._tb_color.color_changed.connect(
            lambda hex_c: self._update_taskbar(lambda tb: setattr(tb, "color", hex_c))
        )
        col.addWidget(SettingCard("Color de tinte", "Color base para acrílico, blur o sólido.", self._tb_color))

        op_wrap, self._tb_opacity_slider, self._tb_opacity_lbl = _slider_row(
            0, 255, 185, "", lambda v: self._update_taskbar(lambda tb: setattr(tb, "opacity", v))
        )
        col.addWidget(SettingCard("Opacidad (0–255)", "Intensidad del tinte aplicado.", op_wrap))

        self._tb_dyn = self._track_toggle(
            True, lambda v: self._update_taskbar(lambda tb: setattr(tb, "dynamic_on_maximize", v))
        )
        col.addWidget(
            SettingCard(
                "Cambio dinámico al maximizar ventana",
                "Al maximizar una ventana, cambia a un estilo más legible.",
                self._tb_dyn,
            )
        )

        self._tb_max_style = QComboBox()
        for label, key in [
            ("Sólido", "solid"),
            ("Acrílico", "acrylic"),
            ("Blur", "blur"),
            ("Por defecto", "default"),
        ]:
            self._tb_max_style.addItem(label, key)
        self._tb_max_style.currentIndexChanged.connect(
            lambda: self._update_taskbar(
                lambda tb: setattr(tb, "maximized_style", str(self._tb_max_style.currentData()))
            )
        )
        col.addWidget(SettingCard("Estilo cuando hay ventana maximizada", "", self._tb_max_style))

        col.addWidget(_section("Modo Dock Flotante (estilo Linux/macOS)"))
        self._tb_dock = self._track_toggle(
            False, lambda v: self._update_taskbar(lambda tb: setattr(tb, "floating_dock", v))
        )
        col.addWidget(
            SettingCard(
                "Recortar como dock flotante",
                "Convierte la barra de Windows en una isla flotante redondeada.",
                self._tb_dock,
            )
        )
        margin_wrap, self._tb_margin_slider, _ = _slider_row(
            0, 30, 12, "%", lambda v: self._update_taskbar(lambda tb: setattr(tb, "dock_margin_percent", v))
        )
        col.addWidget(SettingCard("Margen lateral del dock", "Ancho reducido respecto a los bordes.", margin_wrap))
        rad_wrap, self._tb_radius_slider, _ = _slider_row(
            0, 28, 16, " px", lambda v: self._update_taskbar(lambda tb: setattr(tb, "dock_corner_radius", v))
        )
        col.addWidget(SettingCard("Radio de esquinas", "Curvatura del dock flotante.", rad_wrap))

        col.addWidget(_section("Opciones del Registro de Windows 11 (reversibles)"))
        self._tb_align = QComboBox()
        self._tb_align.addItem("Centrado", "center")
        self._tb_align.addItem("Izquierda", "left")
        self._tb_align.currentIndexChanged.connect(
            lambda: self._update_taskbar(lambda tb: setattr(tb, "alignment", str(self._tb_align.currentData())))
        )
        col.addWidget(SettingCard("Alineación de iconos", "Guarda respaldo antes de modificar.", self._tb_align))

        self._tb_size = QComboBox()
        self._tb_size.addItem("Pequeña", "small")
        self._tb_size.addItem("Normal", "normal")
        self._tb_size.addItem("Grande", "large")
        self._tb_size.currentIndexChanged.connect(
            lambda: self._update_taskbar(lambda tb: setattr(tb, "size", str(self._tb_size.currentData())))
        )
        col.addWidget(SettingCard("Tamaño de la barra", "", self._tb_size))

        self._tb_autohide = self._track_toggle(
            False, lambda v: self._update_taskbar(lambda tb: setattr(tb, "auto_hide", v))
        )
        col.addWidget(SettingCard("Ocultar automáticamente", "Se revela al acercar el cursor.", self._tb_autohide))

        self._tb_hide_search = self._track_toggle(
            False, lambda v: self._update_taskbar(lambda tb: setattr(tb, "hide_search", v))
        )
        col.addWidget(SettingCard("Ocultar búsqueda", "", self._tb_hide_search))
        self._tb_hide_tv = self._track_toggle(
            False, lambda v: self._update_taskbar(lambda tb: setattr(tb, "hide_task_view", v))
        )
        col.addWidget(SettingCard("Ocultar vista de tareas", "", self._tb_hide_tv))
        self._tb_hide_widgets = self._track_toggle(
            False, lambda v: self._update_taskbar(lambda tb: setattr(tb, "hide_widgets", v))
        )
        col.addWidget(SettingCard("Ocultar widgets", "", self._tb_hide_widgets))
        self._tb_clock_sec = self._track_toggle(
            False, lambda v: self._update_taskbar(lambda tb: setattr(tb, "show_clock_seconds", v))
        )
        col.addWidget(SettingCard("Mostrar segundos en el reloj", "", self._tb_clock_sec))

        btn_row = QHBoxLayout()
        btn_reg = QPushButton("Aplicar opciones de Registro")
        btn_reg.setObjectName("primaryBtn")
        btn_reg.clicked.connect(self._ctrl.apply_taskbar_registry_changes)
        btn_exp = QPushButton("Reiniciar Explorer")
        btn_exp.clicked.connect(self._ctrl.backend.restart_explorer)
        btn_res = QPushButton("Restaurar barra original")
        btn_res.setObjectName("dangerBtn")
        btn_res.clicked.connect(self._ctrl.restore_taskbar_only)
        btn_row.addWidget(btn_reg)
        btn_row.addWidget(btn_exp)
        btn_row.addWidget(btn_res)
        col.addLayout(btn_row)
        col.addStretch(1)
        self._stack.addWidget(scroll)

    # ---------------- Page 3: Linux Top Bar ----------------
    def _build_topbar_page(self) -> None:
        scroll, col = _scroll_page()
        col.addLayout(
            _page_header(
                "Barra Linux (Waybar / Polybar)",
                "Detalle opcional: añade una barra superior o inferior flotante con CPU, RAM, red, espacios y botón de apagado.",
            )
        )

        self._top_enabled = self._track_toggle(
            False, lambda v: self._update_cfg(lambda c: setattr(c.top_bar, "enabled", v))
        )
        col.addWidget(
            SettingCard("Activar Barra Linux", "Totalmente opcional y configurable al gusto.", self._top_enabled)
        )

        self._top_style = QComboBox()
        self._top_style.addItem("Píldora flotante", "floating_pill")
        self._top_style.addItem("Islas separadas (Hyprland)", "islands")
        self._top_style.addItem("Barra completa", "full_bar")
        self._top_style.currentIndexChanged.connect(
            lambda: self._update_cfg(lambda c: setattr(c.top_bar, "style", str(self._top_style.currentData())))
        )
        col.addWidget(SettingCard("Estilo visual", "", self._top_style))

        self._top_pos = QComboBox()
        self._top_pos.addItem("Superior", "top")
        self._top_pos.addItem("Inferior", "bottom")
        self._top_pos.currentIndexChanged.connect(
            lambda: self._update_cfg(lambda c: setattr(c.top_bar, "position", str(self._top_pos.currentData())))
        )
        col.addWidget(SettingCard("Posición", "", self._top_pos))

        h_wrap, self._top_h_slider, _ = _slider_row(
            28, 44, 34, " px", lambda v: self._update_cfg(lambda c: setattr(c.top_bar, "height", v))
        )
        col.addWidget(SettingCard("Altura de la barra", "", h_wrap))

        op_wrap, self._top_op_slider, _ = _slider_row(
            60, 255, 215, "", lambda v: self._update_cfg(lambda c: setattr(c.top_bar, "opacity", v))
        )
        col.addWidget(SettingCard("Opacidad de la barra", "", op_wrap))

        self._top_reserve = self._track_toggle(
            False, lambda v: self._update_cfg(lambda c: setattr(c.top_bar, "reserve_screen_space", v))
        )
        col.addWidget(
            SettingCard(
                "Reservar espacio de pantalla (AppBar)",
                "Evita que las ventanas maximizadas queden debajo de la barra en Windows.",
                self._top_reserve,
            )
        )

        col.addWidget(_section("Módulos visibles"))
        self._top_mods: dict[str, ToggleSwitch] = {}
        for field_name, label in [
            ("show_workspaces", "Indicador de espacios de trabajo (1–4)"),
            ("show_active_window", "Título de ventana activa"),
            ("show_clock", "Reloj central"),
            ("show_cpu", "Uso de CPU"),
            ("show_ram", "Uso de RAM"),
            ("show_network", "Velocidad de red"),
            ("show_battery", "Batería (portátiles)"),
            ("show_power_button", "Botón de energía Winux (⏻)"),
        ]:
            sw = self._track_toggle(
                True, lambda v, fn=field_name: self._update_cfg(lambda c: setattr(c.top_bar, fn, v))
            )
            self._top_mods[field_name] = sw
            col.addWidget(SettingCard(label, "", sw))
        col.addStretch(1)
        self._stack.addWidget(scroll)

    # ---------------- Page 4: Linux Details ----------------
    def _build_linux_page(self) -> None:
        scroll, col = _scroll_page()
        col.addLayout(
            _page_header(
                "Detalles Opcionales de Linux",
                "Inspirado en Hyprland, Rofi, Picom y Fastfetch — todos nativos y 100% reversibles.",
            )
        )

        col.addWidget(_section("Lanzador rápido (Rofi / Wofi)"))
        self._lx_rofi = self._track_toggle(
            True, lambda v: self._update_cfg(lambda c: setattr(c.linux_details, "rofi_enabled", v))
        )
        col.addWidget(
            SettingCard(
                "Activar lanzador Rofi (Alt+Space)",
                "Busca apps, calcula '= 12*8', ejecuta '> cmd' o ':agujero'.",
                self._lx_rofi,
            )
        )

        col.addWidget(_section("Bordes y esquinas estilo Hyprland (DWM Win11)"))
        self._lx_borders = self._track_toggle(
            False, lambda v: self._update_cfg(lambda c: setattr(c.linux_details, "hyprland_borders_enabled", v))
        )
        col.addWidget(SettingCard("Activar bordes Hyprland", "Colorea la ventana activa e inactivas.", self._lx_borders))

        self._lx_bcol = ColorSwatchButton("#7c5cff")
        self._lx_bcol.color_changed.connect(
            lambda hex_c: self._update_cfg(lambda c: setattr(c.linux_details, "border_color", hex_c))
        )
        col.addWidget(SettingCard("Color de borde activo", "", self._lx_bcol))

        self._lx_ibcol = ColorSwatchButton("#2a2f45")
        self._lx_ibcol.color_changed.connect(
            lambda hex_c: self._update_cfg(lambda c: setattr(c.linux_details, "inactive_border_color", hex_c))
        )
        col.addWidget(SettingCard("Color de borde inactivo", "", self._lx_ibcol))

        self._lx_corners = QComboBox()
        self._lx_corners.addItem("Por defecto", "default")
        self._lx_corners.addItem("Redondeadas", "round")
        self._lx_corners.addItem("Redondeado suave", "round_small")
        self._lx_corners.addItem("Cuadradas (Arch/i3)", "square")
        self._lx_corners.currentIndexChanged.connect(
            lambda: self._update_cfg(
                lambda c: setattr(c.linux_details, "window_corners", str(self._lx_corners.currentData()))
            )
        )
        col.addWidget(SettingCard("Estilo de esquinas de ventana", "", self._lx_corners))

        col.addWidget(_section("Transparencia de inactivas (estilo Picom)"))
        self._lx_picom = self._track_toggle(
            False, lambda v: self._update_cfg(lambda c: setattr(c.linux_details, "picom_opacity_enabled", v))
        )
        col.addWidget(
            SettingCard("Atenuar ventanas en segundo plano", "Enfoca tu atención en la ventana activa.", self._lx_picom)
        )
        picom_wrap, self._lx_picom_slider, _ = _slider_row(
            70,
            100,
            92,
            "%",
            lambda v: self._update_cfg(lambda c: setattr(c.linux_details, "inactive_window_opacity", v)),
        )
        col.addWidget(SettingCard("Opacidad de ventanas inactivas", "", picom_wrap))

        col.addWidget(_section("Tiling con huecos (gaps)"))
        self._lx_tiling = self._track_toggle(
            False, lambda v: self._update_cfg(lambda c: setattr(c.linux_details, "tiling_enabled", v))
        )
        col.addWidget(
            SettingCard(
                "Atajos de tiling (Ctrl+Alt+Flechas)",
                "Acomoda ventanas a izquierda, derecha, arriba o abajo respetando huecos.",
                self._lx_tiling,
            )
        )
        gap_wrap, self._lx_gap_slider, _ = _slider_row(
            0, 28, 12, " px", lambda v: self._update_cfg(lambda c: setattr(c.linux_details, "tiling_gap", v))
        )
        col.addWidget(SettingCard("Hueco (gap) entre ventanas", "", gap_wrap))

        col.addWidget(_section("HUD de escritorio WinuxFetch"))
        self._lx_fetch = self._track_toggle(
            False, lambda v: self._update_cfg(lambda c: setattr(c.linux_details, "winuxfetch_enabled", v))
        )
        col.addWidget(SettingCard("Mostrar WinuxFetch en el escritorio", "Especificaciones, uptime, CPU y RAM en vivo.", self._lx_fetch))
        self._lx_fetch_pos = QComboBox()
        for label, key in [
            ("Superior derecha", "top_right"),
            ("Superior izquierda", "top_left"),
            ("Inferior derecha", "bottom_right"),
            ("Inferior izquierda", "bottom_left"),
        ]:
            self._lx_fetch_pos.addItem(label, key)
        self._lx_fetch_pos.currentIndexChanged.connect(
            lambda: self._update_cfg(
                lambda c: setattr(c.linux_details, "winuxfetch_position", str(self._lx_fetch_pos.currentData()))
            )
        )
        col.addWidget(SettingCard("Posición del widget", "", self._lx_fetch_pos))
        fop_wrap, self._lx_fetch_op_slider, _ = _slider_row(
            80, 255, 205, "", lambda v: self._update_cfg(lambda c: setattr(c.linux_details, "winuxfetch_opacity", v))
        )
        col.addWidget(SettingCard("Opacidad de WinuxFetch", "", fop_wrap))
        self._lx_fetch_ct = self._track_toggle(
            False, lambda v: self._update_cfg(lambda c: setattr(c.linux_details, "winuxfetch_click_through", v))
        )
        col.addWidget(SettingCard("Permitir clics a través (click-through)", "", self._lx_fetch_ct))

        col.addStretch(1)
        self._stack.addWidget(scroll)

    # ---------------- Page 5: System & Hotkeys ----------------
    def _build_system_page(self) -> None:
        scroll, col = _scroll_page()
        col.addLayout(
            _page_header(
                "Sistema, Atajos y Perfiles",
                "Configura colores, atajos globales, inicio automático y exporta tus combinaciones.",
            )
        )

        self._sys_accent = ColorSwatchButton("#7c5cff")
        self._sys_accent.color_changed.connect(
            lambda hex_c: self._update_cfg(lambda c: setattr(c.system, "accent_color", hex_c), rebuild_theme=True)
        )
        col.addWidget(SettingCard("Color de acento global", "Actualiza la interfaz, la Barra Linux y el lanzador.", self._sys_accent))

        self._sys_hk_power = QLineEdit("Ctrl+Alt+P")
        self._sys_hk_power.editingFinished.connect(
            lambda: self._update_cfg(
                lambda c: setattr(c.shutdown_fx, "power_menu_hotkey", self._sys_hk_power.text().strip() or "Ctrl+Alt+P")
            )
        )
        col.addWidget(SettingCard("Atajo del Menú de Energía", "Ejemplo: Ctrl+Alt+P", self._sys_hk_power))

        self._sys_hk_rofi = QLineEdit("Alt+Space")
        self._sys_hk_rofi.editingFinished.connect(
            lambda: self._update_cfg(
                lambda c: setattr(c.linux_details, "rofi_hotkey", self._sys_hk_rofi.text().strip() or "Alt+Space")
            )
        )
        col.addWidget(SettingCard("Atajo del Lanzador Rofi", "Ejemplo: Alt+Space", self._sys_hk_rofi))

        self._sys_startup = self._track_toggle(
            False, lambda v: self._update_cfg(lambda c: setattr(c.system, "start_with_windows", v))
        )
        col.addWidget(SettingCard("Iniciar con Windows", "Registra Winux en HKCU\\...\\Run.", self._sys_startup))

        self._sys_min = self._track_toggle(
            False, lambda v: self._update_cfg(lambda c: setattr(c.system, "start_minimized", v))
        )
        col.addWidget(SettingCard("Iniciar minimizado en la bandeja", "", self._sys_min))

        self._sys_keep = self._track_toggle(
            False, lambda v: self._update_cfg(lambda c: setattr(c.system, "keep_changes_on_exit", v))
        )
        col.addWidget(
            SettingCard(
                "Mantener cambios al cerrar Winux",
                "Desactivado por seguridad: restaura barra/bordes al salir.",
                self._sys_keep,
            )
        )

        col.addWidget(_section("Importar / Exportar perfil JSON"))
        io_row = QHBoxLayout()
        b_exp = QPushButton("Exportar perfil...")
        b_exp.clicked.connect(self._export_profile)
        b_imp = QPushButton("Importar perfil...")
        b_imp.clicked.connect(self._import_profile)
        b_lnk = QPushButton("Crear acceso directo en Escritorio")
        b_lnk.clicked.connect(self._create_shortcut)
        io_row.addWidget(b_exp)
        io_row.addWidget(b_imp)
        io_row.addWidget(b_lnk)
        col.addLayout(io_row)
        col.addStretch(1)
        self._stack.addWidget(scroll)

    # ---------------- Wiring ----------------
    def _update_cfg(self, mutator: Callable[[WinuxConfig], None], rebuild_theme: bool = False) -> None:
        if self._loading:
            return
        mutator(self._ctrl.config)
        self._ctrl.config.active_preset = "custom"
        self._sync_preset_highlights()
        if rebuild_theme:
            self.apply_theme(self._ctrl.config.system.accent_color)
        self._ctrl.on_config_changed()

    def _update_taskbar(self, mutator) -> None:
        if self._loading:
            return
        mutator(self._ctrl.config.taskbar)
        self._ctrl.config.active_preset = "custom"
        self._tb_preview.update_config(self._ctrl.config.taskbar)
        self._sync_preset_highlights()
        self._ctrl.on_config_changed()

    def _sync_preset_highlights(self) -> None:
        active = self._ctrl.config.active_preset
        for k, card in self._preset_cards.items():
            card.set_active(k == active)

    def sync_from_config(self, cfg: WinuxConfig) -> None:
        self._loading = True
        try:
            self._sync_preset_highlights()

            # Shutdown FX
            self._set_combo(self._fx_anim, cfg.shutdown_fx.animation)
            self._set_combo(self._fx_palette, cfg.shutdown_fx.black_hole_palette)
            self._set_combo(self._fx_origin, cfg.shutdown_fx.origin)
            self._fx_dur.setValue(cfg.shutdown_fx.duration_seconds)
            self._fx_int_slider.setValue(int(round(cfg.shutdown_fx.intensity * 100)))
            self._fx_sound.setChecked(cfg.shutdown_fx.play_sound)
            self._set_combo(self._fx_distro, cfg.shutdown_fx.systemd_distro)
            self._fx_intercept.setChecked(cfg.shutdown_fx.intercept_windows_shutdown)

            # Taskbar
            tb = cfg.taskbar
            self._tb_preview.update_config(tb)
            self._tb_enabled.setChecked(tb.enabled)
            self._set_combo(self._tb_style, tb.style)
            self._tb_color.set_color(tb.color)
            self._tb_opacity_slider.setValue(tb.opacity)
            self._tb_dyn.setChecked(tb.dynamic_on_maximize)
            self._set_combo(self._tb_max_style, tb.maximized_style)
            self._tb_dock.setChecked(tb.floating_dock)
            self._tb_margin_slider.setValue(tb.dock_margin_percent)
            self._tb_radius_slider.setValue(tb.dock_corner_radius)
            self._set_combo(self._tb_align, tb.alignment)
            self._set_combo(self._tb_size, tb.size)
            self._tb_autohide.setChecked(tb.auto_hide)
            self._tb_hide_search.setChecked(tb.hide_search)
            self._tb_hide_tv.setChecked(tb.hide_task_view)
            self._tb_hide_widgets.setChecked(tb.hide_widgets)
            self._tb_clock_sec.setChecked(tb.show_clock_seconds)

            # Top Bar
            tp = cfg.top_bar
            self._top_enabled.setChecked(tp.enabled)
            self._set_combo(self._top_style, tp.style)
            self._set_combo(self._top_pos, tp.position)
            self._top_h_slider.setValue(tp.height)
            self._top_op_slider.setValue(tp.opacity)
            self._top_reserve.setChecked(tp.reserve_screen_space)
            for fn, sw in self._top_mods.items():
                sw.setChecked(bool(getattr(tp, fn)))

            # Linux Details
            ld = cfg.linux_details
            self._lx_rofi.setChecked(ld.rofi_enabled)
            self._lx_borders.setChecked(ld.hyprland_borders_enabled)
            self._lx_bcol.set_color(ld.border_color)
            self._lx_ibcol.set_color(ld.inactive_border_color)
            self._set_combo(self._lx_corners, ld.window_corners)
            self._lx_picom.setChecked(ld.picom_opacity_enabled)
            self._lx_picom_slider.setValue(ld.inactive_window_opacity)
            self._lx_tiling.setChecked(ld.tiling_enabled)
            self._lx_gap_slider.setValue(ld.tiling_gap)
            self._lx_fetch.setChecked(ld.winuxfetch_enabled)
            self._set_combo(self._lx_fetch_pos, ld.winuxfetch_position)
            self._lx_fetch_op_slider.setValue(ld.winuxfetch_opacity)
            self._lx_fetch_ct.setChecked(ld.winuxfetch_click_through)

            # System
            self._sys_accent.set_color(cfg.system.accent_color)
            self._sys_hk_power.setText(cfg.shutdown_fx.power_menu_hotkey)
            self._sys_hk_rofi.setText(cfg.linux_details.rofi_hotkey)
            self._sys_startup.setChecked(cfg.system.start_with_windows)
            self._sys_min.setChecked(cfg.system.start_minimized)
            self._sys_keep.setChecked(cfg.system.keep_changes_on_exit)
            self.apply_theme(cfg.system.accent_color)
        finally:
            self._loading = False

    @staticmethod
    def _set_combo(combo: QComboBox, value: str) -> None:
        idx = combo.findData(value)
        if idx >= 0:
            combo.setCurrentIndex(idx)

    def _create_shortcut(self) -> None:
        ok, msg = self._ctrl.backend.create_desktop_power_shortcut("Apagar con Winux")
        if ok:
            QMessageBox.information(self, "Winux", f"Acceso directo listo:\n{msg}")
        else:
            QMessageBox.warning(self, "Winux", f"No se pudo crear el acceso directo:\n{msg}")

    def _confirm_restore_all(self) -> None:
        ans = QMessageBox.question(
            self,
            "Restaurar Windows original",
            "¿Restaurar la barra de tareas, bordes de ventana y desactivar los extras de Linux?",
        )
        if ans == QMessageBox.StandardButton.Yes:
            self._ctrl.restore_all_windows_defaults()

    def _export_profile(self) -> None:
        path, _ = QFileDialog.getSaveFileName(
            self, "Exportar perfil Winux", "mi_perfil_winux.json", "JSON (*.json)"
        )
        if path:
            self._ctrl.export_current_profile(Path(path))
            QMessageBox.information(self, "Winux", f"Perfil exportado a:\n{path}")

    def _import_profile(self) -> None:
        path, _ = QFileDialog.getOpenFileName(
            self, "Importar perfil Winux", "", "JSON (*.json)"
        )
        if path:
            try:
                self._ctrl.import_and_apply_profile(Path(path))
            except Exception as exc:
                QMessageBox.warning(self, "Winux", f"No se pudo importar:\n{exc}")
