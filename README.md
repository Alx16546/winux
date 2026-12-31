# Winux alpha 2.5.0 (Aesthetic Desktop Widgets + Linux Bar Fixes)

Utilidad de personalización nativa en **Rust** para **Windows 10/11** con **5 widgets estéticos Liquid Glass para el escritorio**, **Barra Linux sin duplicados ni borde superior molesto en modo islas**, **9 animaciones vectoriales definidas** (WGSL + CPU Rayon), **apagado continuo en negro puro**, **menú de bandeja aislado** y **actualizaciones desde GitHub (`Alx16546/winux`)**.

> **Novedad en alpha 2.5.0**: Se corrige el bug que abría **dos barras Linux que se trababan entre sí** (guarda de instancia única Win32 + aislamiento de modos standalone), se elimina la **línea/marco exterior de Windows en modo islas flotantes** (`strip_frameless_window_chrome` + diseño limpio sin cajas anidadas) y se añaden **5 widgets estéticos Liquid Glass** con nueva página **Widgets** en el Centro de Control.

---

## Novedades principales de Winux alpha 2.5.0

- **Corrección de Barra Linux duplicada (instancia única)**:
  - Mutex y eventos Win32 con nombre (`Local\Winux_SingleInstance_Mutex_v1`): volver a abrir `Winux.exe` o el acceso directo `--power-menu` enfoca la instancia existente en lugar de lanzar una segunda barra.
  - Los modos standalone (`--preview`, `--power-menu`) ya no renderizan ni fijan la barra superior ni widgets; además el backend filtra todos los títulos propios de Winux incluso entre procesos.
- **Modo islas flotantes limpio (sin línea ni "islas entre islas")**:
  - Se elimina el estilo `WS_CAPTION | WS_BORDER` y la tira no cliente de 1 px (`WM_NCCALCSIZE = 0` + `DWMNCRP_DISABLED` + `DWMWCP_DONOTROUND`) de las ventanas transparentes flotantes de Winux.
  - En modo **Islas**, la barra superior tiene altura uniforme, margen vertical de 1 px sin recortes y métricas inline con punto de color (sin píldoras ni bordes anidados dentro de cada isla).
- **5 nuevos widgets estéticos Liquid Glass** (nueva pestaña **Widgets** + comando Rofi `:widgets`):
  - **Reloj estético**: modo **Digital** editorial con barra de progreso de minutos o **Analógico** vectorial minimalista.
  - **Calendario minimalista**: cuadrícula mensual en español con el día actual resaltado.
  - **Anillos de sistema**: CPU, RAM y disco con arcos animados y tira opcional de red y batería.
  - **Saludo y nota**: *Buenos días / tardes / noches* con emblema solar/atardecer/lunar, nombre, nota personal y uptime.
  - **Visualizador ambiental**: 3 estilos vectoriales (*Aurora*, *Barras* y *Órbita*) modulados suavemente por la carga de CPU.
- **Funciones heredadas**:
  - 9 animaciones vectoriales definidas (*Agujero Negro*, *Supernova*, *Iris Minimalista*, *Retro Arcade*, *Osciloscopio*, *TV CRT*, *Systemd TTY*, *Matrix*, *Glitch*) con apagado continuo en negro puro `#000000`, 8 perfiles, bandeja Win32 aislada, inicio automático y autoactualización desde GitHub.

---

## Instalación y ejecución en Windows

### Opción recomendada (Release ZIP)
1. Descarga **`Winux-v2.5.0-Windows-x64.zip`** desde GitHub Releases.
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