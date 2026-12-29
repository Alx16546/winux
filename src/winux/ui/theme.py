from __future__ import annotations


def _hex_to_rgb(hex_color: str) -> tuple[int, int, int]:
    cleaned = hex_color.strip().lstrip("#")
    if len(cleaned) != 6:
        return 124, 92, 255
    try:
        return int(cleaned[0:2], 16), int(cleaned[2:4], 16), int(cleaned[4:6], 16)
    except ValueError:
        return 124, 92, 255


def _shift(hex_color: str, factor: float) -> str:
    r, g, b = _hex_to_rgb(hex_color)
    r = max(0, min(255, int(r * factor)))
    g = max(0, min(255, int(g * factor)))
    b = max(0, min(255, int(b * factor)))
    return f"#{r:02x}{g:02x}{b:02x}"


def build_stylesheet(accent_hex: str = "#7c5cff") -> str:
    accent = accent_hex if accent_hex.startswith("#") and len(accent_hex) == 7 else "#7c5cff"
    hover = _shift(accent, 1.15)
    pressed = _shift(accent, 0.85)
    ar, ag, ab = _hex_to_rgb(accent)

    return f"""
QWidget {{
    color: #e6e9f5;
    font-family: "Segoe UI", "Inter", "Noto Sans", sans-serif;
    font-size: 13px;
}}

QMainWindow, QWidget#rootWindow {{
    background-color: #0d0f18;
}}

QFrame#sidebar {{
    background-color: #111420;
    border-right: 1px solid #232840;
}}

QLabel#brandTitle {{
    font-size: 20px;
    font-weight: 700;
    color: #f8fafc;
    letter-spacing: 0.5px;
}}

QLabel#brandSubtitle {{
    font-size: 11px;
    color: #94a0c4;
}}

QLabel#pageTitle {{
    font-size: 22px;
    font-weight: 700;
    color: #f8fafc;
}}

QLabel#pageSubtitle {{
    font-size: 13px;
    color: #94a0c4;
}}

QLabel#sectionLabel {{
    font-size: 11px;
    font-weight: 700;
    color: #7c88ad;
    text-transform: uppercase;
    letter-spacing: 1px;
}}

QLabel#statusPill {{
    background-color: rgba({ar}, {ag}, {ab}, 38);
    border: 1px solid rgba({ar}, {ag}, {ab}, 125);
    color: #e6e9f5;
    border-radius: 12px;
    padding: 4px 12px;
    font-size: 11px;
    font-weight: 600;
}}

QPushButton#navBtn {{
    text-align: left;
    padding: 10px 14px;
    border: 1px solid transparent;
    border-radius: 10px;
    color: #a8b3d6;
    background-color: transparent;
    font-weight: 500;
}}

QPushButton#navBtn:hover {{
    background-color: #1b2033;
    color: #f8fafc;
}}

QPushButton#navBtn:checked {{
    background-color: rgba({ar}, {ag}, {ab}, 46);
    border: 1px solid rgba({ar}, {ag}, {ab}, 120);
    color: #ffffff;
    font-weight: 600;
}}

QFrame#settingCard {{
    background-color: #141726;
    border: 1px solid #242a42;
    border-radius: 12px;
}}

QFrame#heroCard {{
    background: qlineargradient(
        x1: 0, y1: 0, x2: 1, y2: 1,
        stop: 0 #181c30,
        stop: 0.6 #1c1934,
        stop: 1 rgba({ar}, {ag}, {ab}, 62)
    );
    border: 1px solid rgba({ar}, {ag}, {ab}, 115);
    border-radius: 14px;
}}

QLabel#cardTitle {{
    font-size: 14px;
    font-weight: 600;
    color: #f1f5f9;
}}

QLabel#cardDesc {{
    font-size: 12px;
    color: #8f9bc0;
}}

QPushButton {{
    background-color: #1e2438;
    border: 1px solid #2e3654;
    border-radius: 9px;
    padding: 8px 14px;
    color: #e6e9f5;
    font-weight: 500;
}}

QPushButton:hover {{
    background-color: #272e47;
    border-color: #3f4a70;
}}

QPushButton:pressed {{
    background-color: #171c2d;
}}

QPushButton#primaryBtn {{
    background-color: {accent};
    border: 1px solid {hover};
    color: #ffffff;
    font-weight: 600;
}}

QPushButton#primaryBtn:hover {{
    background-color: {hover};
}}

QPushButton#primaryBtn:pressed {{
    background-color: {pressed};
}}

QPushButton#dangerBtn {{
    background-color: rgba(239, 68, 68, 40);
    border: 1px solid rgba(239, 68, 68, 120);
    color: #fca5a5;
    font-weight: 600;
}}

QPushButton#dangerBtn:hover {{
    background-color: rgba(239, 68, 68, 72);
    color: #ffffff;
}}

QComboBox, QLineEdit, QSpinBox, QDoubleSpinBox {{
    background-color: #1c2033;
    border: 1px solid #2e3654;
    border-radius: 8px;
    padding: 6px 10px;
    color: #f1f5f9;
    min-width: 140px;
}}

QComboBox:hover, QLineEdit:hover, QSpinBox:hover, QDoubleSpinBox:hover {{
    border-color: {accent};
}}

QComboBox::drop-down {{
    border: none;
    width: 24px;
}}

QComboBox QAbstractItemView {{
    background-color: #161a2b;
    border: 1px solid #2e3654;
    selection-background-color: {accent};
    color: #f1f5f9;
    outline: none;
}}

QSlider::groove:horizontal {{
    height: 6px;
    border-radius: 3px;
    background-color: #252c45;
}}

QSlider::sub-page:horizontal {{
    background-color: {accent};
    border-radius: 3px;
}}

QSlider::handle:horizontal {{
    background-color: #f8fafc;
    border: 2px solid {accent};
    width: 16px;
    height: 16px;
    margin: -6px 0;
    border-radius: 9px;
}}

QScrollArea {{
    border: none;
    background-color: transparent;
}}

QScrollArea > QWidget > QWidget {{
    background-color: transparent;
}}

QScrollBar:vertical {{
    background: transparent;
    width: 8px;
    margin: 4px 0;
}}

QScrollBar::handle:vertical {{
    background: #2b324e;
    min-height: 28px;
    border-radius: 4px;
}}

QScrollBar::handle:vertical:hover {{
    background: {accent};
}}

QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {{
    height: 0px;
}}
"""
