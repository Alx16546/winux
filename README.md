# Winux alpha 1.3.6 (Windows Autostart + GitHub Auto-Update + Liquid Glass)

Programa de personalización nativo en **Rust** para **Windows 10/11** con **inicio automático al arrancar Windows**, **verificación y actualización desde GitHub (`Alx16546/winux`)**, **Barra Linux fijada exactamente al espacio reservado**, **solo Modo Oscuro / Modo Claro** en **Liquid Glassmorphism**, **tipografía Apple (SF Pro / Inter) y Google (Roboto / Google Sans)** y animaciones fluidas estilo **Apple** (escala `0.97` al pulsar).

> **Novedad en alpha 1.3.6**: Winux ahora se inicia automáticamente con Windows (`HKCU\...\Run` con migración única desde versiones anteriores) y verifica en segundo plano si hay una versión más reciente en **GitHub (`Alx16546/winux`)**, con banner **Liquid Glass**, instalación en 1 clic para Windows y enlace directo al release.

---

## Novedades principales de Winux alpha 1.3.6

- **Inicio automático con Windows (activado por defecto)**:
  - Registra `Winux.exe --autostart` (o `--autostart --minimized`) en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
  - Limpia automáticamente cualquier entrada deshabilitada antigua en `Explorer\StartupApproved\Run`.
  - Migración única (`system.autostart_migrated`) para activar el arranque automático en configuraciones previas (`alpha 1.0–1.3.5`) sin sobreescribir si luego lo desactivas manualmente.
- **Verificación de actualizaciones en GitHub (`Alx16546/winux`)**:
  - Consulta en segundo plano `releases/latest` (con respaldo a `releases?per_page=5` y reintentos automáticos tras arrancar Windows para esperar a la red).
  - Banner **Liquid Glass** en *Inicio y Perfiles*, punto indicador en *Sistema y Atajos*, tarjeta de estado con botón **Buscar ahora** / **Instalar** / **GitHub**, opción en el icono de bandeja y comando `--check-update`.
  - En Windows, descarga y valida el `.zip` (`Winux.exe` ≥ 500 KB con cabecera `MZ`) desde hosts oficiales de GitHub, y lo reemplaza reiniciando automáticamente (o abre la carpeta extraída si la ruta está protegida).
- **Funciones heredadas y mejoradas**:
  - **Barra Linux fijada al espacio reservado** (`register_appbar_ex` + `compute_top_bar_rect_in_appbar` + `pin_window_rect`).
  - **Solo Modo Oscuro / Modo Claro** con fondos seda Liquid Glass adaptativos y `DWMWA_USE_IMMERSIVE_DARK_MODE`.
  - **Tipografía Apple (SF Pro / Inter) y Google (Google Sans / Roboto)** integrada sin conexión.
  - **Animaciones fluidas** (`SpringSpec::FLUID`, `SpringSpec::ELASTIC`, `0.97` press, `Dynamic Island`, Rofi Spotlight, Menú de Energía radial, `ArmedConfirm`) y **27 iconos vectoriales**.

---

## Instalación y ejecución en Windows

### Opción recomendada (Release ZIP)
1. Descarga **`Winux-v1.3.6-Windows-x64.zip`** desde GitHub Releases.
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
Incluye validación semántica del shader WGSL con `naga`, pruebas del ciclo asíncrono/prearmado de apagado, geometría AppBar/pinning/workarea/tiling (`top`/`bottom` y cuadrantes), compatibilidad retroactiva y migración única de `config.json` (`alpha 1.0–1.3.6`), parser/comparador SemVer/validador de URLs y script de actualización en `updater_tests.rs`, temas Oscuro/Claro y fuentes Apple/Google, 27 iconos vectoriales, estabilidad de resortes `FLUID`/`ELASTIC`, banner de actualización y presupuesto 30+ FPS en todas las páginas.