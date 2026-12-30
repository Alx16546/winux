# Winux v1.1 ❖ (Rust + GPU WGSL)

Programa de personalización nativo en **Rust** para **Windows 10/11** con **detalles opcionales de Linux** y animaciones cinematográficas de apagado aceleradas por **GPU (WGSL / `wgpu`) a 60–240+ FPS**.

> **Reescrito completamente en Rust para v1.1**: adiós Python/PySide6 y adiós tirones de 15 FPS. Ahora es un ejecutable único ultrarrápido con shaders GPU nativos, fallback multicore con `rayon`, hilos en segundo plano sin bloqueos y compatibilidad total con tus perfiles y respaldos de v1.0.

---

## Novedades principales de Winux v1.1

- **Reescritura 100% en Rust (`eframe`/`egui` + `wgpu`)**: inicio instantáneo, consumo mínimo de RAM y ejecutable nativo único sin Python.
- **Shaders GPU en WGSL (60–240+ FPS)**: los efectos corren directamente en tu tarjeta gráfica a resolución nativa con lente gravitacional relativista, turbulencia volumétrica fBm, efecto Doppler y filtrado bilineal por hardware.
- **Fallback CPU multicore con `rayon`**: si no hay GPU dedicada o seleccionas *CPU Multicore*, todos los núcleos renderizan en paralelo con tablas precalculadas (LUTs) y cero asignaciones por cuadro.
- **Nuevo efecto: Supernova Cósmica (`supernova`)**: implosión gravitacional, detonación de onda de choque cromática con rayos volumétricos, destello estelar y brasas cósmicas.
- **Nuevo perfil en 1 clic: *Supernova Ultra (GPU v1.1)***.
- **Nuevo HUD de FPS en vivo**: muestra FPS, milisegundos por cuadro y motor activo (`GPU WGSL` / `CPU Rayon` / `TTY Nativo`).
- **Audio procedural ampliado**: nuevos sintetizadores WAV nativos en Rust para **Supernova** y **Glitch Cyber**, además de **Agujero Negro** y **TV CRT**.
- **Nuevo comando `--benchmark`**: mide al instante el rendimiento real (ms/frame y FPS) de cada efecto.
- **Win32 más ligero**: hilos dedicados para telemetría (`sysinfo`), atajos globales (`RegisterHotKey`) y aplicación de barra/bordes con caché inteligente *dirty-state*.

---

## Características principales

### 1. Animaciones de apagado a pantalla completa (60–240+ FPS)
- **Agujero Negro (Interstellar / Violeta Cósmico / Estrella Azul / Carmesí)**: lente gravitacional tipo Gargantúa, arcos de Einstein, disco de acreción turbulento animado, anillo de fotones, chispas orbitales y destello final de implosión.
- **Supernova Cósmica** *(Nuevo v1.1)*: compresión hacia un núcleo incandescente, onda expansiva relativista y brasas cósmicas.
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
- **Vista previa en vivo** dentro del Centro de Control.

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
1. Descarga **`Winux-v1.1.0-Windows-x64.zip`** desde GitHub Releases.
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
Winux.exe --preview supernova    # Probar Supernova Cósmica (v1.1)
Winux.exe --preview systemd_linux
Winux.exe --power-menu           # Abrir directamente el Menú de Energía
Winux.exe --minimized            # Iniciar en la bandeja del sistema
Winux.exe --restore              # Restaurar barra y bordes originales
Winux.exe --benchmark            # Medir FPS/ms del motor multicore Rust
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
Incluye validación semántica del shader WGSL con `naga`, pruebas de compatibilidad de configuración v1.0/v1.1, verificación de layouts Win32 ABI, síntesis WAV y renderizado de todos los efectos.