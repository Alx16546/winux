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

echo [Winux alpha 2.6.0] Compilando ejecutable nativo Rust (Reloj Liquid Glass + Barra Linux inteligente + WinuxFetch fusionado)...
cargo build --release
if errorlevel 1 (
    echo [Winux] ERROR durante la compilacion con Cargo.
    pause
    exit /b 1
)

echo [Winux] Compilacion completada: target\release\Winux.exe
pause
