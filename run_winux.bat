@echo off
setlocal
cd /d "%~dp0"

if exist "target\release\Winux.exe" (
    start "" "target\release\Winux.exe" %*
    exit /b 0
)

where cargo >nul 2>nul
if errorlevel 1 (
    echo [Winux] ERROR: No se encontro target\release\Winux.exe ni Rust/Cargo en el PATH.
    echo [Winux] Descarga el ZIP compilado desde Releases o instala Rust en https://rustup.rs/
    pause
    exit /b 1
)

echo [Winux alpha 1.3.2] Compilando por primera vez con Cargo...
cargo build --release
if errorlevel 1 (
    echo [Winux] ERROR al compilar Winux.
    pause
    exit /b 1
)

start "" "target\release\Winux.exe" %*
