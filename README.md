# Winux alpha 1.3.2 (Liquid Glass + Quality/Performance Modes)

Programa de personalización nativo en **Rust** para **Windows 10/11** con **detalles opcionales de Linux**, estética **Liquid Glassmorphism** con reflejos especulares curvos, **Modo Calidad** y **Modo Rendimiento** seleccionables en 1 clic, iconos vectoriales minimalistas procedurales, diseño adaptable a cualquier resolución/DPI y animaciones estilo **Apple** (escala `0.97` al pulsar).

> **Novedad en alpha 1.3.2**: cristal **Liquid Glassmorphism** inspirado en ondas sedosas con reflejos direccionales curvos, dispersión cromática sutil y sombras flotantes — más un **Modo Rendimiento** plano ultraligero (sin reflejos ni sombras) que puedes alternar desde la barra lateral o desde *Sistema y Atajos*.

---

## Novedades principales de Winux alpha 1.3.2

- **Liquid Glassmorphism (Modo Calidad)**:
  - Fondo ambiental `192×128` rediseñado con ondas sedosas diagonales, cresta nacarada, onda cian secundaria y neblina atmosférica superior izquierda.
  - Óptica procedural en cada panel, botón, tarjeta, toggle, segmento, toast, modal, Menú de Energía, Barra Linux, Rofi y WinuxFetch: sombra flotante suave, cuerpo translúcido esmerilado, velo volumétrico interno y borde especular curvo de doble arco con ligera refracción prismática.
- **Modo Rendimiento (plano ultraligero)**:
  - Un solo clic en la píldora inferior de la barra lateral (`Modo Calidad` / `Modo Rendimiento`) o en *Sistema y Atajos*.
  - Desactiva el fondo con textura, sombras, velos internos y reflejos especulares; renderiza superficies planas nítidas de alto contraste (1 primitiva por tarjeta).
  - Se guarda automáticamente en `config.json` (`system.ui_mode`) y se conserva al cambiar de perfil de Windows.
- **26 iconos vectoriales minimalistas (`src/ui/icons.rs`)**: añade `Sparkle` (Calidad) y `Bolt` (Rendimiento) junto a los 24 iconos geométricos sin emojis ni glifos chuecos.
- **Benchmark dual (`--benchmark`)**: mide por separado **Modo Calidad (Liquid Glass)** y **Modo Rendimiento (Flat)** en las 6 páginas de la UI y en el motor multicore.
- **Mantiene intactas las mejoras de alpha 1.3.1**: diseño responsivo (`700×480` a 4K/ultrawide), DPI `PerMonitorV2` en overlays, corrección del recuadro negro del Dock Flotante en Windows 11, hover estable y píldora lateral alineada.

---

## Características principales

### 1. Animaciones de apagado a pantalla completa (60–240+ FPS)
- **Agujero Negro (Interstellar / Violeta Cósmico / Estrella Azul / Carmesí)**: lente gravitacional tipo Gargantúa, arcos de Einstein, disco de acreción turbulento animado, anillo de fotones, chispas orbitales y destello final de implosión.
- **Supernova Cósmica** *(v1.1)*: compresión hacia un núcleo incandescente, onda expansiva relativista y brasas cósmicas.
- **Systemd Linux TTY**: consola clásica de apagado (`[  OK  ] Stopped ...`) usando procesos reales y encabezado de *Arch Linux*, *Winux OS 1.1*, *Ubuntu*, *Fedora* o *Debian*.
- **TV CRT Retro**: distorsión de barril, líneas de escaneo y aplastamiento vertical hacia un punto de fósforo.
- **Lluvia Matrix**: glifos procedurales verdes en 84 columnas disolviendo el escritorio.
- **Glitch Cyber RGB**: aberración cromática, cortes horizontales, líneas neón y estática digital.
- **Menú de Energía Winux** (`Ctrl+Alt+P`): Apagar, Reiniciar, Suspender, Bloquear o **Vista Previa segura** (cancela con `Esc` o clic fuera).

### 2. Barra de tareas al gusto
- Estilos en vivo vía Win32 `SetWindowCompositionAttribute`: **Acrílico**, **Blur**, **Transparente**, **Sólido**, **Oculta** o **Por defecto**.
- **Cambio dinámico** al maximizar una ventana (incluyendo expansión automática del Dock Flotante).
- **Modo Dock Flotante** (`SetWindowRgn` con propiedad GDI segura, recorte de hijos XAML, limpieza DWM y márgenes/radio ajustables).
- Opciones reversibles del Registro de Windows 11 con respaldo automático en `%APPDATA%\Winux\backup_state.json`.
- **Vista previa en vivo** animada dentro del Centro de Control.

### 3. Detalles opcionales de Linux
- **Barra Linux (Waybar / Polybar)**: *píldora flotante*, *islas separadas* o *barra completa*, arriba o abajo, con espacios de trabajo, ventana activa, reloj, CPU, RAM, red, batería y botón de energía vectorial.
- **Lanzador rápido estilo Rofi** (`Alt+Space`): búsqueda difusa cacheada de apps, calculadora segura (`= 24*7` con copia al portapapeles), ejecución de comandos (`> cmd`) y acciones Winux (`:agujero`, `:supernova`, `:systemd`, `:crt`, `:matrix`, `:glitch`, `:apagar`, `:config`, `:barra`, `:restaurar`).
- **Bordes y esquinas estilo Hyprland** (DWM `DWMWA_BORDER_COLOR` y `DWMWA_WINDOW_CORNER_PREFERENCE`).
- **Opacidad de ventanas inactivas estilo Picom**.
- **Tiling con huecos (gaps)** mediante `Ctrl+Alt+Flechas`.
- **WinuxFetch**: HUD de escritorio tipo Fastfetch/Neofetch con modo *click-through*.

### 4. Perfiles en 1 clic
1. **Windows Clásico / Restaurar**
2. **Agujero Negro Cósmico**
3. **Supernova Ultra (GPU v1.1)**
4. **Hyprland Neon (Linux Rice)**
5. **Arch Minimal / TTY**
6. **Retro CRT Cyber**

---

## Instalación y ejecución en Windows

### Opción recomendada (Release ZIP)
1. Descarga **`Winux-v1.3.2-Windows-x64.zip`** desde GitHub Releases.
2. Descomprime el ZIP en una carpeta.
3. Haz doble clic en **`Winux.exe`** (no requiere Python ni dependencias).

### Compilar desde código fuente
Requiere **Rust stable** (`https://rustup.rs/`):
```powershell
cargo build --release
# o doble clic en build_exe.bat
```
El ejecutable queda en `target\release\Winux.exe`.

### Línea de comandos útil
```powershell
Winux.exe                        # Abrir Centro de Control
Winux.exe --preview black_hole   # Probar Agujero Negro (seguro)
Winux.exe --preview supernova    # Probar Supernova Cósmica
Winux.exe --preview systemd_linux
Winux.exe --power-menu           # Abrir directamente el Menú de Energía
Winux.exe --minimized            # Iniciar en la bandeja del sistema
Winux.exe --restore              # Restaurar barra y bordes originales
Winux.exe --benchmark            # Medir FPS/ms en Modo Calidad, Modo Rendimiento y motor multicore
Winux.exe --simulate             # Modo simulación (sin tocar Win32)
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

## Pruebas automatizadas

```bash
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```
Incluye validación semántica del shader WGSL con `naga`, pruebas de 26 iconos vectoriales procedurales, óptica Liquid Glass vs plano en Modo Rendimiento, layout responsivo en pantallas pequeñas/medianas/grandes, estabilidad de hover en tarjetas, física de resortes y escala `0.97`, presupuesto de rendimiento 30+ FPS en ambos modos y todas las páginas de la UI, compatibilidad de configuración alpha 1.0.0 / alpha 1.1.0 / alpha 1.3.0 / alpha 1.3.1 / alpha 1.3.2, predicados del Dock Flotante y layouts Win32 ABI, síntesis WAV y renderizado de todos los efectos.