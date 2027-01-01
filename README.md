# Winux alpha 2.6.0 (Liquid Glass Desktop Clock + Smart Fullscreen Bar + Unified WinuxFetch)

Utilidad de personalización nativa en **Rust** para **Windows 10/11** con **transformación fluida del reloj de la Barra Linux a reloj Liquid Glass estilo pantalla de bloqueo en escritorio vacío**, **Barra Linux siempre visible que se oculta automáticamente en pantalla completa**, **integración de WinuxFetch con la barra de rendimiento al ir al escritorio**, **5 widgets estéticos**, **9 animaciones vectoriales definidas** y **actualizaciones desde GitHub (`Alx16546/winux`)**.

> **Novedad en alpha 2.6.0**: Al ir al escritorio sin ventanas abiertas (o pulsar `Win+D`), el reloj central de la Barra Linux se **transforma suavemente** en un **reloj grande estilo Liquid Glass** con fecha (`Vie 1 de ene`) y tipografía cristalina translúcida con contorno nítido; la Barra Linux permanece **siempre visible** cuando no hay apps en pantalla completa y **se oculta automáticamente** al abrir juegos, videos o ventanas `F11` en pantalla completa; y **WinuxFetch se fusiona con la barra de rendimiento** de la Barra Linux al ir al escritorio.

---

## Novedades principales de Winux alpha 2.6.0

- **Transformación fluida a Reloj Liquid Glass en escritorio vacío**:
  - Detecta automáticamente cuándo estás en el escritorio sin ventanas visibles (ignorando ventanas UWP ocultas `DWMWA_CLOAKED` y soportando `Win+D`).
  - El reloj central de la Barra Linux se desvanece y se transforma con física de resorte suave en un reloj grande centrado con encabezado de fecha (`Vie 1 de ene`) y dígitos vectoriales SDF estilo Liquid Glass translúcido con bisel óptico y borde fino nítido (100% *click-through* para no bloquear iconos del escritorio).
  - Al abrir o restaurar cualquier ventana, regresa suavemente a la Barra Linux.
- **Barra Linux siempre visible con auto-ocultado en pantalla completa**:
  - Mantiene la Barra Linux siempre fijada (`HWND_TOPMOST`) y visible mientras no haya aplicaciones en pantalla completa (incluso sin reserva AppBar).
  - Detecta juegos en pantalla completa (Direct3D / sin bordes), videos y navegadores en `F11` en el monitor principal para ocultar la barra limpiamente y devolverla al salir.
- **WinuxFetch fusionado con la barra de rendimiento en el escritorio**:
  - Al ir al escritorio sin ventanas, la telemetría de la Barra Linux (`CPU`, `RAM`, `RX`, `BAT`) se desvanece suavemente y se unifica dentro del HUD de **WinuxFetch**, anclado directamente junto a la barra con logo vectorial, estado del sistema, barras animadas y tira integrada de red (`RX`/`TX`) y batería.
  - Configurable desde el Centro de Control (*Barra Linux* y *Detalles Linux -> WinuxFetch*).
- **Funciones heredadas**:
  - 5 widgets estéticos Liquid Glass (*Reloj*, *Calendario*, *Anillos de sistema*, *Saludo*, *Visualizador ambiental*), guarda de instancia única Win32, modo islas limpio sin borde superior, 9 animaciones vectoriales definidas con apagado continuo en negro puro `#000000`, 8 perfiles, bandeja Win32 aislada, inicio automático y autoactualización desde GitHub.

---

## Instalación y ejecución en Windows

### Opción recomendada (Release ZIP)
1. Descarga **`Winux-v2.6.0-Windows-x64.zip`** desde GitHub Releases.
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