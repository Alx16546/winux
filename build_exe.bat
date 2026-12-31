@echo off
setlocal
cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 (
    echo [Winux] ERROR: Rust/Cargo no esta instalado en el PATH.
    echo [Winux] Instalalo desde https://rustup.rs/ y vuelve a ejecutar este archivo.
    pause
    exit /b 1
)

echo [Winux alpha 2.0.0] Compilando ejecutable nativo Rust (Graficos vectoriales redondeados + 9 animaciones + apagado continuo)...
cargo build --release
if errorlevel 1 (
    echo [Winux] ERROR durante la compilacion con Cargo.
    pause
    exit /b 1
)

echo [Winux] Compilacion completada: target\release\Winux.exe
pause
