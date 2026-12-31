# Winux v1.3 ❖ (Flat Glass + Apple Motion)

Programa de personalización nativo en **Rust** para **Windows 10/11** con **detalles opcionales de Linux**, interfaz **Flat Design + Glassmorphism**, animaciones de resorte estilo **Apple** (escala `0.97` al pulsar) y optimización adaptativa con meta de **30+ FPS mínimos en cualquier PC**.

> **Novedad en v1.3**: rediseño visual completo de la aplicación y del Menú de Energía a **Flat Glassmorphism** con físicas de resorte amortiguado, 0% CPU en reposo y optimizaciones profundas — **sin alterar** las transformaciones de Windows.

---

## Novedades principales de Winux v1.3

- **Flat Design + Glassmorphism**: tarjetas de cristal plano con bordes especulares de 1px y fondo ambiental pre-renderizado en caché GPU (`192×128`) que reacciona al color de acento.
- **Animaciones estilo Apple (`MotionEngine`)**:
  - *Press feedback* elástico `scale 1.0 → 0.97` al pulsar botones, tarjetas de perfil, interruptores, chips de estado y tarjetas del Menú de Energía.
  - Píldora deslizante en la barra lateral, controles segmentados animados, toggles tipo iOS con estiramiento del botón, sliders con halo de enfoque y entradas direccionales escalonadas.
  - Notificación flotante tipo *Dynamic Island*, modal de confirmación animado y vista previa de barra de tareas con morphing suave.
- **Optimización profunda (meta 30+ FPS en cualquier PC)**:
  - Repintado bajo demanda (0% CPU/GPU cuando las animaciones reposan).
  - Nivel adaptativo (`Alta Fluidez` / `Adaptativo 30+ FPS`) con histéresis automática.
  - Hilos de telemetría y Win32 estacionados en `Condvar`, guardado `config.json` con *debounce*, caché de resolución y *dirty-state* para AppBar/Registro/Atajos/Tema.
  - Benchmark ampliado (`--benchmark`) para medir el rendimiento de las 6 páginas de la UI y del motor multicore.

---

## Características principales

### 1. Animaciones de apagado a pantalla completa (60–240+ FPS)
- **Agujero Negro (Interstellar / Violeta Cósmico / Estrella Azul / Carmesí)**: lente gravitacional tipo Gargantúa, arcos de Einstein, disco de acreción turbulento animado, anillo de fotones, chispas orbitales y destello final de implosión.
- **Supernova Cósmica** *(v1.1)*: compresión hacia un núcleo incandescente, onda expansiva relativista y brasas cósmicas.
- **Systemd Linux TTY**: consola clásica de apagado (`[  OK  ] Stopped ...`) usando procesos reales y encabezado de *Arch Linux*, *Winux OS 1.1*, *Ubuntu*, *Fedora* o *Debian*.
- **TV CRT Retro**: distorsión de barril, líneas de escaneo y aplastamiento vertical hacia un punto de fósforo.
- **Lluvia Matrix**: glifos procedurales verdes en 84 columnas disolviendo el escritorio.
- **Glitch Cyber RGB**: aberración cromática, cortes horizontales, líneas neón y estática digital.
- **Menú de Energía Winux** (`Ctrl+Alt+P`): Apagar, Reiniciar, Suspender, Bloquear o **Vista Previa segura** (cancela con `Esc`).

### 2. Barra de tareas al gusto
- Estilos en vivo vía Win32 `SetWindowCompositionAttribute`: **Acrílico**, **Blur**, **Transparente**, **Sólido**, **Oculta** o **Por defecto**.
- **Cambio dinámico** al maximizar una ventana.
- **Modo Dock Flotante** (`SetWindowRgn` con propiedad GDI segura y márgenes/radio ajustables).
- Opciones reversibles del Registro de Windows 11 con respaldo automático en `%APPDATA%\Winux\backup_state.json`.
- **Vista previa en vivo** animada dentro del Centro de Control.

### 3. Detalles opcionales de Linux
- **Barra Linux (Waybar / Polybar)**: *píldora flotante*, *islas separadas* o *barra completa*, arriba o abajo, con espacios de trabajo, ventana activa, reloj, CPU, RAM, red, batería y botón `⏻`.
- **Lanzador rápido estilo Rofi** (`Alt+Space`): búsqueda difusa de apps, calculadora segura (`= 24*7` con copia al portapapeles), ejecución de comandos (`> cmd`) y acciones Winux (`:agujero`, `:supernova`, `:systemd`, `:crt`, `:matrix`, `:glitch`, `:apagar`, `:config`, `:barra`, `:restaurar`).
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
1. Descarga **`Winux-v1.3.0-Windows-x64.zip`** desde GitHub Releases.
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
Winux.exe --benchmark            # Medir FPS/ms de la UI v1.3 y motor multicore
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
Incluye validación semántica del shader WGSL con `naga`, pruebas de física de resortes y escala `0.97`, presupuesto de rendimiento 30+ FPS en todas las páginas de la UI, compatibilidad de configuración v1.0/v1.1/v1.3, verificación de layouts Win32 ABI, síntesis WAV y renderizado de todos los efectos.