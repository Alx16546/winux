# Winux alpha 2.0.0 (Vector Graphics UI + 3 New Animations + Continuous Shutdown)

Utilidad de personalización nativa en **Rust** para **Windows 10/11** con **9 animaciones vectoriales definidas** (WGSL + CPU Rayon), **toda la interfaz con bordes redondeados y gráficos procedurales nítidos**, **apagado continuo en negro puro sin volver al escritorio**, **menú de bandeja aislado en un hilo Win32 dedicado**, **inicio automático con Windows** y **actualizaciones desde GitHub (`Alx16546/winux`)**.

> **Novedad en alpha 2.0.0**: Llegan **3 nuevas animaciones procedurales** (`MinimalIris`, `RetroArcade` y `RetroScope`), se reemplazan las vistas cuadradas/ASCII por **gráficos vectoriales redondeados ultra definidos en toda la app** (incluyendo galería 3×3 interactiva, WinuxFetch y menú de energía), y las animaciones de energía mantienen **negro continuo en todos los monitores** hasta que el equipo se apaga (sin el parpadeo de 1 segundo al escritorio).

---

## Novedades principales de Winux alpha 2.0.0

- **3 nuevas animaciones vectoriales de alta definición (cero aspecto borroso / IA)**:
  - **Iris Minimalista (`minimal_iris`)**: obturador geométrico de 6 hojas con líneas de precisión, anillo de acento y audio minimalista sintetizado.
  - **Retro Arcade (`retro_arcade`)**: sol vectorial segmentado con perspectiva en cuadrícula años 80 y audio retro synth sintetizado.
  - **Osciloscopio (`retro_scope`)**: trazo de fósforo vectorial con retícula analógica, onda amortiguada doble y audio de barrido sintetizado.
  - Todas las animaciones existentes (*Agujero Negro*, *Supernova*, *TV CRT*, *Systemd TTY*, *Matrix*, *Glitch*) ahora usan primitivas SDF redondeadas y anti-aliasing analítico en WGSL y CPU Rayon.
- **Toda la interfaz con bordes redondeados nítidos y gráficos vectoriales**:
  - Galería interactiva **3×3 de gráficos vectoriales** en *Efectos de energía* con etiqueta de categoría, selección directa y vista previa rápida.
  - Miniatura vectorial en vivo dentro del selector del *Menú de Energía*, emblemas vectoriales redondeados en *WinuxFetch HUD* (reemplazando el arte ASCII), cápsulas de telemetría en la barra superior, tarjetas y botones con curvas suaves (`corner_steps` aumentado, `feathering = 1.0`, `bezier_tolerance = 0.08`) y ventanas nativas Windows 11 con `DWMWCP_ROUND`.
  - **8 perfiles incluidos**: se añaden `minimal_studio` y `retro_arcade_80s`.
- **Apagado continuo sin parpadeo al escritorio**:
  - Nuevo estado `OverlayPhase::HoldingBlackout` que mantiene negro sólido `#000000` en todos los monitores después de terminar la animación hasta que Windows completa el apagado/reinicio/cierre de sesión.
  - El comando de apagado (`shutdown`) se ejecuta con `CREATE_NO_WINDOW`, sin restaurar la barra de tareas ni el AppBar antes del apagado, y sin bloquear `WM_CLOSE` durante el cierre del sistema.
- **Funciones heredadas**:
  - Menú de bandeja aislado en hilo Win32 dedicado (`winux-tray-loop`), inicio automático con Windows (`HKCU\...\Run`) y verificación/actualización en 1 clic desde GitHub (`Alx16546/winux`).

---

## Instalación y ejecución en Windows

### Opción recomendada (Release ZIP)
1. Descarga **`Winux-v2.0.0-Windows-x64.zip`** desde GitHub Releases.
2. Descomprime el ZIP en una carpeta con permisos de escritura (para permitir actualizaciones automáticas en 1 clic).
3. Haz doble clic en **`Winux.exe`** (no requiere Python ni dependencias).

### Compilar desde código fuente
```powershell
cargo build --release
# o doble clic en build_exe.bat
```

### Línea de comandos útil
```powershell
Winux.exe                          # Abrir Centro de Control
Winux.exe --autostart              # Inicio automático (reintenta conexión con GitHub)
Winux.exe --check-update           # Comprobar si hay nueva versión en GitHub y salir
Winux.exe --preview black_hole     # Probar Agujero Negro (seguro)
Winux.exe --preview supernova      # Probar Supernova Cósmica
Winux.exe --preview minimal_iris   # Probar Iris Minimalista (nuevo)
Winux.exe --preview retro_arcade   # Probar Retro Arcade Vector (nuevo)
Winux.exe --preview retro_scope    # Probar Osciloscopio Vectorial (nuevo)
Winux.exe --preview systemd_linux  # Probar Systemd TTY
Winux.exe --power-menu             # Abrir directamente el Menú de Energía
Winux.exe --minimized              # Iniciar en la bandeja del sistema
Winux.exe --restore                # Restaurar barra y bordes originales
Winux.exe --benchmark              # Medir FPS/ms en Modo Oscuro/Claro y motor multicore
Winux.exe --simulate               # Modo simulación (sin tocar Win32)
```

---

## Atajos de teclado predeterminados

| Atajo | Acción |
| --- | --- |
| `Ctrl+Alt+P` | Abrir Menú de Energía Winux |
| `Alt+Space` | Abrir / cerrar Lanzador rápido Rofi (`:iris`, `:arcade`, `:osciloscopio`) |
| `Ctrl+Alt+Flechas` | Tiling de ventana activa (izquierda, derecha, arriba, abajo) |
| `Ctrl+Alt+1..4` | Cuadrantes de tiling (si se activa en *Detalles Linux*) |
| `Esc` | Cancelar vista previa, confirmación o cerrar menús flotantes |

---

## Pruebas automatizadas

```bash
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```
Incluye validación semántica del shader WGSL con `naga` (128 bytes de `ShutdownUniforms`), evolución y cierre en negro de las 9 animaciones, síntesis WAV de 7 efectos de audio, ciclo de vida asíncrono y apagado continuo (`HoldingBlackout` con despacho único), verificación de límites de los 9 gráficos vectoriales de animación y 4 emblemas WinuxFetch, los 8 perfiles y validación de las 9 claves en `config_tests.rs`, comandos Rofi (`:iris`, `:arcade`, `:osciloscopio`), filtros Shell/AppBar/tiling en `win32_tests.rs`, `updater_tests.rs`, temas Oscuro/Claro + fuentes Apple/Google y presupuesto 30+ FPS / `< 250` primitivas en todas las páginas.