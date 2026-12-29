@echo off
setlocal
cd /d "%~dp0"

if not exist ".venv\Scripts\python.exe" (
    echo [Winux] Creando entorno virtual...
    python -m venv .venv
    if errorlevel 1 (
        echo [Winux] ERROR: No se encontro Python 3.10+ en el PATH.
        pause
        exit /b 1
    )
    echo [Winux] Instalando dependencias...
    ".venv\Scripts\python.exe" -m pip install --upgrade pip
    ".venv\Scripts\python.exe" -m pip install -r requirements.txt
    if errorlevel 1 (
        echo [Winux] ERROR: Fallo la instalacion de dependencias.
        pause
        exit /b 1
    )
)

set "PYTHONPATH=%~dp0src"
start "" ".venv\Scripts\pythonw.exe" -m winux %*
if errorlevel 1 (
    echo [Winux] Ejecutando en modo consola para ver diagnosticos...
    ".venv\Scripts\python.exe" -m winux %*
    pause
)
