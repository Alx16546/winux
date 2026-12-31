# Winux alpha 1.3.5 (Dark/Light Liquid Glass + Google/Apple Fonts + Fluid Animations + Adaptive Bar)

Programa de personalización nativo en **Rust** para **Windows 10/11** con **Barra Linux fijada exactamente al espacio reservado**, **solo Modo Oscuro / Modo Claro** en **Liquid Glassmorphism**, **tipografía Apple (SF Pro / Inter) y Google (Roboto / Google Sans)** intercambiable al instante, **27 iconos vectoriales minimalistas** y animaciones fluidas estilo **Apple** (escala `0.97` al pulsar).

> **Novedad en alpha 1.3.5**: la **Barra Linux** se fija al rectángulo exacto aprobado por Windows (`register_appbar_ex` + `pin_window_rect`), eliminando el espacio vacío superior; la app usa únicamente **Modo Oscuro / Modo Claro** con fondos seda adaptativos; incorpora fuentes **Apple (Inter/SF Pro)** y **Google (Roboto/Google Sans)**; y mejora todas las animaciones con resortes `FLUID` y `ELASTIC`.

---

## Novedades principales de Winux alpha 1.3.5

- **Barra Linux fijada al espacio reservado (cero hueco vacío arriba)**:
  - `register_appbar_ex` devuelve el rectángulo exacto aprobado por `ABM_QUERYPOS` → `ABM_SETPOS`.
  - `compute_top_bar_rect_in_appbar` posiciona la barra estrictamente dentro de su franja reservada (con soporte DPI `PerMonitorV2` y guardia contra `outer_rect` drift).
  - `pin_window_rect` mantiene `"Winux Top Bar"` anclada **antes** de adaptar otras ventanas en `EnforcementWorker`, evitando que Explorer la empuje hacia abajo.
- **Solo Modo Oscuro / Modo Claro (`system.theme_mode`)**:
  - Crossfade suave al alternar tema en 1 clic desde la píldora inferior de la barra lateral o *Sistema y Atajos*.
  - Fondos de seda Liquid Glass independientes para Modo Oscuro y Modo Claro, barra de título nativa (`DWMWA_USE_IMMERSIVE_DARK_MODE`), Barra Linux, Rofi, WinuxFetch, Menú de Energía y modal prearmado.
- **Tipografía Apple y Google (`system.font_style`)**:
  - **Apple (`apple`)**: *SF Pro* si está instalada en Windows o **Inter** integrada (`assets/fonts/Inter-Regular.otf`, OFL-1.1).
  - **Google (`google`)**: *Google Sans / Product Sans* si está instalada en Windows o **Roboto** integrada (`assets/fonts/Roboto-Regular.ttf`, Apache-2.0).
- **Animaciones mejoradas en toda la app (`30+ FPS`, `0%` en reposo)**:
  - Resortes `FLUID` y `ELASTIC` con estiramiento por velocidad en la píldora lateral, `glass_segmented` y workspaces de la Barra Linux.
  - Ripple suave e icono animado en botones (`0.97` press), estiramiento de gota en toggles, pop en sliders, ola en `taskbar_preview`, `Dynamic Island` elástico en toasts, Spotlight pop-in + fila deslizante en Rofi, escalonado radial en Menú de Energía y `ArmedConfirm` fluido.
  - 27 iconos vectoriales minimalistas (`src/ui/icons.rs`, incluye `Icon::Sun`).

---

## Instalación y ejecución en Windows

### Opción recomendada (Release ZIP)
1. Descarga **`Winux-v1.3.5-Windows-x64.zip`** desde GitHub Releases.
2. Descomprime el ZIP en una carpeta.
3. Haz doble clic en **`Winux.exe`** (no requiere Python ni dependencias).

### Compilar desde código fuente
```powershell
cargo build --release
# o doble clic en build_exe.bat
```

### Línea de comandos útil
```powershell
Winux.exe                        # Abrir Centro de Control
Winux.exe --preview black_hole   # Probar Agujero Negro (seguro)
Winux.exe --preview supernova    # Probar Supernova Cósmica
Winux.exe --preview systemd_linux
Winux.exe --power-menu           # Abrir directamente el Menú de Energía
Winux.exe --minimized            # Iniciar en la bandeja del sistema
Winux.exe --restore              # Restaurar barra y bordes originales
Winux.exe --benchmark            # Medir FPS/ms en Modo Oscuro/Claro y motor multicore
Winux.exe --simulate             # Modo simulación (sin tocar Win32)
```

---

## Atajos de teclado predeterminados

| Atajo | Acción |
| --- | --- |
| `Ctrl+Alt+P` | Abrir Menú de Energía Winux |
| `Alt+Space` | Abrir / cerrar Lanzador rápido Rofi |
| `Ctrl+Alt+Flechas` | Tiling de ventana activa (izquierda, derecha, arriba, abajo) |
| `Ctrl+Alt+1..4` | Cuadrantes de tiling (si se activa en *Detalles Linux*) |
| `Esc` | Cancelar vista previa, confirmación o cerrar menús flotantes |

---

## Pruebas automatizadas

```bash
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```
Incluye validación semántica del shader WGSL con `naga`, pruebas del ciclo asíncrono/prearmado de apagado, geometría AppBar/pinning/workarea/tiling (`top`/`bottom` y cuadrantes), compatibilidad retroactiva de `config.json` (`alpha 1.0–1.3.5`), temas Oscuro/Claro y fuentes Apple/Google, 27 iconos vectoriales, estabilidad de resortes `FLUID`/`ELASTIC`, layout responsivo, culling y presupuesto 30+ FPS en todas las páginas.