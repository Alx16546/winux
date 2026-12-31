# Winux alpha 1.3.7 (Flat Glass UI + Tray Menu Fix + Auto-Update)

Utilidad de personalización nativa en **Rust** para **Windows 10/11** con estética **Flat UI + Glassmorphism sobrio** inspirada en **macOS System Settings / Google Material 3**, **menú de bandeja aislado en un hilo Win32 dedicado**, **inicio automático al arrancar Windows** y **verificación y actualización desde GitHub (`Alx16546/winux`)**.

> **Novedad en alpha 1.3.7**: Se corrige de raíz el cierre del menú contextual al mover el mouse desde el menú de aplicaciones en segundo plano (`^`), se mejoran la restauración desde ventana minimizada y el foco de los menús flotantes, y la interfaz adopta un diseño formal, serio y profesional estilo Apple / Google.

---

## Novedades principales de Winux alpha 1.3.7

- **Corrección definitiva del menú de bandeja en Windows 10/11**:
  - El icono de bandeja y su menú contextual ahora se ejecutan en un **hilo Win32 dedicado (`winux-tray-loop`)**, completamente aislado del hilo principal de `eframe`/`winit`.
  - Se desactiva `menu_on_left_click` para evitar que clic izquierdo abra simultáneamente el menú y robe el foco cerrándolo al instante.
  - Los trabajadores en segundo plano pausan automáticamente sus ajustes (`Shell_TrayWnd`, `SetWindowRgn`, DWM, `HWND_TOPMOST`) mientras un menú contextual (`#32768`) o el flyout de iconos ocultos (`NotifyIconOverflowWindow` / `TopLevelWindowForOverflowXamlIsland`) está abierto.
  - El despertar desde bandeja funciona aunque la barra superior y el HUD estén desactivados, y restaurar desde la ventana minimizada (`-`) ejecuta `Minimized(false)` + `SW_RESTORE` + `SetForegroundWindow`.
- **Correcciones adicionales**:
  - Foco inicial garantizado en **Opciones de energía** y **Lanzador rápido (Rofi)**, con cierre automático de Rofi al perder el foco.
  - Contraste automático (`contrast_text_on`) en botones primarios, indicador de espacio de trabajo, Rofi y barras de WinuxFetch sobre colores de acento claros.
  - Color nativo de barra de título DWM (`DWMWA_CAPTION_COLOR`) alineado con Modo Oscuro y Modo Claro en Windows 11, y limpieza inmediata del icono de bandeja al salir.
- **Rediseño formal Flat UI + Glassmorphism (macOS / Apple / Google)**:
  - Paletas neutras grafito (Oscuro) y porcelana (Claro), fondo ambiental arquitectónico, bordes `1px` nítidos y reflejos ópticos neutros sin halos neón ni dispersión prismática.
  - Barra lateral simplificada, sección **Acerca de Winux** limpia y copy ejecutivo en español.
- **Funciones heredadas**:
  - Inicio automático con Windows (`HKCU\...\Run` con migración única desde `alpha 1.0–1.3.5`).
  - Verificación y actualización en 1 clic desde GitHub (`Alx16546/winux`).
  - Barra superior fijada al espacio reservado (`ABM_QUERYPOS` → `ABM_SETPOS` + `pin_window_rect`), fuentes Apple/Google y animaciones fluidas (`0.97` press, `30+ FPS`).

---

## Instalación y ejecución en Windows

### Opción recomendada (Release ZIP)
1. Descarga **`Winux-v1.3.7-Windows-x64.zip`** desde GitHub Releases.
2. Descomprime el ZIP en una carpeta con permisos de escritura (para permitir actualizaciones automáticas en 1 clic).
3. Haz doble clic en **`Winux.exe`** (no requiere Python ni dependencias).

### Compilar desde código fuente
```powershell
cargo build --release
# o doble clic en build_exe.bat
```

### Línea de comandos útil
```powershell
Winux.exe                        # Abrir Centro de Control
Winux.exe --autostart            # Inicio automático (reintenta conexión con GitHub)
Winux.exe --check-update         # Comprobar si hay nueva versión en GitHub y salir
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
Incluye validación semántica del shader WGSL con `naga`, pruebas del ciclo asíncrono/prearmado de apagado, geometría AppBar/pinning/workarea/tiling (`top`/`bottom` y cuadrantes), filtros de clases de Shell/menús/flyouts en `win32_tests.rs`, compatibilidad retroactiva y migración única de `config.json` (`alpha 1.0–1.3.7`), parser/comparador SemVer/validador de URLs y script de actualización en `updater_tests.rs`, temas Oscuro/Claro y fuentes Apple/Google, 27 iconos vectoriales, estabilidad de resortes `FLUID`/`ELASTIC`, banner de actualización y presupuesto 30+ FPS en todas las páginas.