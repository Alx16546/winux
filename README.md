# Winux alpha 1.3.1 (Flat Glass + Minimalist Vector Icons)

Programa de personalización nativo en **Rust** para **Windows 10/11** con **detalles opcionales de Linux**, interfaz **Flat Design + Glassmorphism**, iconos vectoriales minimalistas procedurales, diseño adaptable a cualquier resolución/DPI, animaciones estilo **Apple** (escala `0.97` al pulsar) y optimización adaptativa con meta de **30+ FPS mínimos en cualquier PC**.

> **Novedad en alpha 1.3.1**: rediseño completo a iconos vectoriales minimalistas, verdadero **Flat Glass** sin halos ni biseles 3D, adaptación responsiva + corrección DPI `PerMonitorV2` en todos los monitores, y corrección del recuadro negro del Dock Flotante en la barra de tareas de Windows 11.

---

## Novedades principales de Winux alpha 1.3.1

- **Iconos vectoriales minimalistas (`src/ui/icons.rs`)**: 24 iconos geométricos estilo SF Symbols / Lucide dibujados con precisión vectorial (sin emojis ni glifos Unicode chuecos) centrados y recortados dentro de cada botón y tarjeta.
- **Flat Design real + Glassmorphism neutro**: eliminados halos de neón, brillos/biseles blancos superiores, barras laterales ruidosas, divisores horizontales y tarjetas azuladas opacas; ahora usa cristal neutro plano con bordes de `1px` y fondo ambiental suave pre-renderizado en caché GPU (`192×128`).
- **Diseño responsivo y DPI `PerMonitorV2`**: funciona de forma limpia desde `700×480` hasta 4K/ultrawide; los menús y barras secundarias (`top_bar`, `winuxfetch`, `rofi_launcher`, `power_menu` y `shutdown_overlay`) escalan correctamente en coordenadas lógicas de Windows.
- **Corrección del Dock Flotante (barra de tareas)**:
  - Sin recuadro negro al recortar la barra: caché de `SetWindowCompositionAttribute`, supresión de bordes/renderizado no-cliente DWM, recorte de hijos XAML (`Windows.UI.Composition.DesktopWindowContentBridge` en Windows 11), `SWP_FRAMECHANGED`, invalidación del escritorio y `DwmFlush`.
  - Respeta `dynamic_on_maximize` para expandirse automáticamente al maximizar una ventana.
  - Vista previa de barra con fondo atmosférico suave y autoajuste de iconos para no pisar el reloj.
- **Correcciones de UI y textura**:
  - Píldora deslizante del menú lateral alineada al píxel con el botón activo.
  - Eliminada oscilación de hover en `setting_card`, parpadeo del chip de estado y superposiciones en `preset_card` / `top_bar`.
  - Etiquetas de estilo `tb_max` en español, caché de búsqueda en Rofi, reinicio de animación de `toast`, cierre con `Esc` / clic fuera en modales y Menú de Energía.
- **Animaciones estilo Apple y meta 30+ FPS**: *press feedback* elástico `scale 1.0 → 0.97`, física de resorte estable, repintado bajo demanda (0% CPU/GPU en reposo) y nivel adaptativo automático.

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
1. Descarga **`Winux-v1.3.1-Windows-x64.zip`** desde GitHub Releases.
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
Winux.exe --benchmark            # Medir FPS/ms de la UI alpha 1.3.1 y motor multicore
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
Incluye validación semántica del shader WGSL con `naga`, pruebas de iconos vectoriales procedurales, layout responsivo en pantallas pequeñas/medianas/grandes, estabilidad de hover en tarjetas, física de resortes y escala `0.97`, presupuesto de rendimiento 30+ FPS en todas las páginas de la UI, compatibilidad de configuración alpha 1.0.0 / alpha 1.1.0 / alpha 1.3.0 / alpha 1.3.1, predicados del Dock Flotante y layouts Win32 ABI, síntesis WAV y renderizado de todos los efectos.