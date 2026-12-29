# Winux ❖

Programa de personalización para **Windows 10/11** con **detalles opcionales de Linux** y animaciones cinematográficas de apagado (como un **agujero negro tipo Gargantúa tragándose todo el escritorio**).

---

## Características principales

### 1. Animaciones de apagado a pantalla completa (60 FPS)
- **Agujero Negro (Interstellar / Violeta Cósmico / Estrella Azul / Carmesí)**: captura tu escritorio en tiempo real, distorsiona la imagen en espiral gravitacional con lente de Einstein, revela un campo estelar, disco de acreción luminoso, chispas orbitales y destello final de implosión — con audio sub-grave sintetizado en NumPy.
- **Systemd Linux TTY**: consola clásica de apagado (`[  OK  ] Stopped ...`) usando procesos reales de tu equipo y el encabezado de tu distro favorita (*Arch Linux*, *Ubuntu*, *Fedora*, *Debian*, *Winux OS*).
- **TV CRT Retro**: aplastamiento vertical tipo televisor de tubo hacia una línea de fósforo brillante y punto central.
- **Lluvia Matrix**: cascada de glifos verdes disolviendo el escritorio.
- **Glitch Cyber RGB**: aberración cromática, cortes horizontales y estática digital.
- **Menú de Energía Winux** (`Ctrl+Alt+P` o acceso directo en el escritorio): Apagar, Reiniciar, Suspender, Bloquear o **Vista Previa segura** (puedes cancelar con `Esc` en vista previa o durante el primer segundo).

### 2. Barra de tareas al gusto
- Estilos en vivo vía Win32 `SetWindowCompositionAttribute`: **Acrílico**, **Blur**, **Transparente**, **Sólido**, **Oculta** o **Por defecto**.
- **Cambio dinámico** cuando maximizas una ventana.
- **Modo Dock Flotante** (recorte redondeado `SetWindowRgn` con márgenes y radio ajustables).
- Opciones del Registro de Windows 11 **con respaldo automático** (`backup_state.json`): alineación centrada/izquierda, tamaño, ocultar búsqueda, vista de tareas, widgets, auto-ocultar y segundos en el reloj.
- **Vista previa en vivo** dentro del Centro de Control.

### 3. Detalles opcionales de Linux (activar solo los que quieras)
- **Barra Linux (Waybar / Polybar)**: estilos *píldora flotante*, *islas separadas* o *barra completa*, arriba o abajo, con espacios de trabajo, ventana activa, reloj, CPU, RAM, red, batería y botón de energía `⏻`.
- **Lanzador rápido estilo Rofi** (`Alt+Space`): búsqueda difusa de apps instaladas, calculadora integrada (`= 24*7`), ejecución de comandos (`> cmd`) y acciones Winux (`:agujero`, `:systemd`, `:crt`, `:apagar`, `:config`, `:restaurar`).
- **Bordes y esquinas estilo Hyprland** (DWM `DWMWA_BORDER_COLOR` y `DWMWA_WINDOW_CORNER_PREFERENCE`).
- **Opacidad de ventanas inactivas estilo Picom**.
- **Tiling con huecos (gaps)** mediante `Ctrl+Alt+Flechas`.
- **WinuxFetch**: widget HUD tipo Fastfetch/Neofetch para el escritorio con CPU/RAM en vivo y modo *click-through*.

### 4. Perfiles en 1 clic
1. **Windows Clásico / Restaurar**
2. **Agujero Negro Cósmico**
3. **Hyprland Neon (Linux Rice)**
4. **Arch Minimal / TTY**
5. **Retro CRT Cyber**

---

## Instalación y ejecución en Windows

### Opción rápida (`run_winux.bat`)
1. Instala **Python 3.10+** (marcando *Add Python to PATH*).
2. Haz doble clic en `run_winux.bat`.
   - Crea el entorno virtual `.venv`, instala `PySide6`, `numpy` y `psutil`, y abre Winux automáticamente.

### Compilar un ejecutable único (`Winux.exe`)
- Haz doble clic en `build_exe.bat` (o usa el artefacto `Winux-Windows-x64` generado por GitHub Actions en `.github/workflows/build-windows.yml`).
- El ejecutable queda en `dist\Winux.exe`.

### Línea de comandos útil
```powershell
python -m winux                        # Abrir Centro de Control
python -m winux --preview black_hole   # Probar Agujero Negro (seguro)
python -m winux --preview systemd_linux
python -m winux --power-menu           # Abrir directamente el Menú de Energía
python -m winux --minimized            # Iniciar en la bandeja del sistema
python -m winux --restore              # Restaurar barra y bordes originales
python -m winux --simulate             # Modo simulación (sin tocar Win32)
```

---

## Atajos de teclado predeterminados

| Atajo | Acción |
| --- | --- |
| `Ctrl+Alt+P` | Abrir Menú de Energía Winux |
| `Alt+Space` | Abrir / cerrar Lanzador rápido Rofi |
| `Ctrl+Alt+Flechas` | Tiling de ventana activa (si está activado) |
| `Esc` | Cancelar vista previa o cerrar menús flotantes |

---

## Seguridad y restauración

- Antes de tocar cualquier clave del Registro de la barra de tareas, Winux guarda el estado original en `%APPDATA%\Winux\backup_state.json`.
- Por defecto, al cerrar Winux se **restauran** la barra de tareas, los bordes DWM y la opacidad de ventanas (configurable con *"Mantener cambios al cerrar Winux"*).
- También puedes restaurar todo en cualquier momento desde **Restaurar TODO a Windows original** o ejecutando `python -m winux --restore`.
- Las animaciones de prueba nunca apagan tu equipo.

---

## Pruebas automatizadas

En Linux/Windows (con el entorno virtual instalado):
```bash
QT_QPA_PLATFORM=offscreen pytest -v
```