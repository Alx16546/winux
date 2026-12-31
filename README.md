# Winux alpha 1.3.4 (Liquid Glass + Linux Total + Pre-Armed Power)

Programa de personalización nativo en **Rust** para **Windows 10/11** con **detalles opcionales de Linux completamente personalizables**, **Barra Linux adaptable** que evita que las ventanas la tapen, **confirmación prearmada con animación precargada en GPU** (sin trabas al apagar), estética **Liquid Glassmorphism** con **Modo Calidad / Modo Rendimiento**, 26 iconos vectoriales minimalistas y animaciones estilo **Apple** (escala `0.97` al pulsar).

> **Novedad en alpha 1.3.4**: adaptación automática de ventanas bajo la **Barra Linux**, personalización completa de *Barra Linux*, *Rofi*, *Hyprland*, *Picom*, *Tiling* y *WinuxFetch*, y botón de **Apagar** en la Barra Linux con **confirmación prearmada y animación ya cargada en memoria** para arrancar sin tirones.

---

## Novedades principales de Winux alpha 1.3.4

- **Barra Linux adaptable a las ventanas (`src/platform/windows_backend.rs`, `src/platform/win32_types.rs`)**:
  - Protocolo Win32 `ABM_QUERYPOS` → `ABM_SETPOS` corregido para re-fijar el grosor exacto del AppBar y usar coordenadas reales del monitor principal.
  - `reserve_screen_space` y `adapt_open_windows` activados por defecto: desplaza/reajusta automáticamente ventanas normales y maximizadas que invadan la Barra Linux (evitando bucles y sin pelear con el arrastre del ratón).
  - Detección y re-registro automático del HWND de la Barra Linux si el viewport se recrea tras cerrar el overlay de apagado.
  - Tiling con conciencia de borde (`top`/`bottom`), monitor activo y separación de huecos interiores (`tiling_gap`) y exteriores (`tiling_outer_gap`).
- **Detalles de Linux completamente personalizables (`config.json` 100% retrocompatible)**:
  - **Barra Linux**: color de fondo, acento personalizado opcional, radio de esquinas, márgenes X/Y, cantidad de espacios de trabajo (`1–8`), botón lanzador configurable, reloj `24h/12h` con fecha/segundos opcionales y confirmación prearmada de energía.
  - **Rofi**: ancho, límite de resultados, color de fondo, opacidad, acento personalizado, radio de esquinas, placeholder, validación de atajo en vivo, botón de prueba y navegación teclado/ratón sin conflictos con auto-scroll.
  - **Hyprland (DWM Win11)**: ocultar borde en inactivas, excluir maximizadas y colorear la barra de título nativa (`DWMWA_CAPTION_COLOR`) con restauración completa.
  - **Picom**: opacidad independiente para ventana activa e inactivas, exclusión de maximizadas y limpieza real de `WS_EX_LAYERED` al desactivar/restaurar.
  - **Tiling**: hueco interior + margen exterior y **cuadrantes opcionales (`Ctrl+Alt+1..4`)**; la flecha arriba ahora ajusta a la mitad superior.
  - **WinuxFetch**: 5 estilos ASCII (`Winux`, `Arch`, `Tux`, `Minimal`, `Sin logo`), título personalizado, color de fondo/acento, radio, margen, campos activables individualmente (OS, Uptime, Perfil, Disco, CPU, RAM) y separación automática de la Barra Linux.
- **Apagado prearmado desde la Barra Linux (cero tirones)**:
  - `ShutdownOverlayState::start_async` mueve la captura del escritorio, listado de procesos, LUTs CPU y síntesis WAV fuera del hilo de UI (`< 0.1 ms`).
  - Precalienta el pipeline WGSL y sube la textura del escritorio a VRAM antes de mostrar la tarjeta Liquid Glass **«¿Estás seguro de que quieres apagar?»** con la animación lista en el fotograma inicial.
  - Permite cambiar acción (`Apagar / Reiniciar / Suspender / Bloquear / Vista previa`), confirmar con clic/`Enter` o cancelar con `Esc`.
- **Correcciones adicionales de auditoría**:
  - Salida limpia en modo `--power-menu` al descartar el menú sin elegir acción.
  - Culling de tarjetas fuera de pantalla en `setting_card` para mantener **30+ FPS** incluso en páginas con muchos controles.
  - Validación de atajos globales en tiempo real antes de re-registrar y normalización de `-0.0` a `0.0` en la calculadora segura (`math_eval`).

---

## Características principales

### 1. Animaciones de apagado a pantalla completa (60–240+ FPS)
- **Agujero Negro (Interstellar / Violeta Cósmico / Estrella Azul / Carmesí)**
- **Supernova Cósmica** *(v1.1)*
- **Systemd Linux TTY** (*Arch Linux*, *Winux OS 1.1*, *Ubuntu*, *Fedora* o *Debian*)
- **TV CRT Retro**
- **Lluvia Matrix**
- **Glitch Cyber RGB**
- **Menú de Energía Winux** (`Ctrl+Alt+P`) y **Confirmación Prearmada** desde la Barra Linux.

### 2. Barra de tareas al gusto
- Estilos en vivo vía Win32 `SetWindowCompositionAttribute`: **Acrílico**, **Blur**, **Transparente**, **Sólido**, **Oculta** o **Por defecto**.
- **Cambio dinámico** al maximizar y **Modo Dock Flotante** sin recuadro negro.
- Opciones reversibles del Registro de Windows 11 con respaldo en `%APPDATA%\Winux\backup_state.json`.

### 3. Modo Calidad (Liquid Glass) / Modo Rendimiento (Flat)
- Cambio rápido en 1 clic desde la píldora inferior de la barra lateral o *Sistema y Atajos*, persistente en `config.json` (`system.ui_mode`).
- 26 iconos vectoriales minimalistas (`src/ui/icons.rs`).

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
1. Descarga **`Winux-v1.3.4-Windows-x64.zip`** desde GitHub Releases.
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
Winux.exe --benchmark            # Medir FPS/ms en Modo Calidad, Modo Rendimiento y motor multicore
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
Incluye validación semántica del shader WGSL con `naga`, pruebas del ciclo asíncrono/prearmado de apagado, geometría AppBar/workarea/tiling (`top`/`bottom` y cuadrantes), compatibilidad retroactiva de configuración `alpha 1.0–1.3.4`, límites de resultados en Rofi, normalización `-0` en `math_eval`, 26 iconos vectoriales, óptica Liquid Glass vs Modo Rendimiento, layout responsivo, culling y presupuesto 30+ FPS en todas las páginas.