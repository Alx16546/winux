@echo off
setlocal
cd /d "%~dp0"

if not exist ".venv\Scripts\python.exe" (
    echo [Winux] Creando entorno virtual de compilacion...
    python -m venv .venv
    if errorlevel 1 (
        echo [Winux] ERROR: Python 3.10+ no esta instalado.
        pause
        exit /b 1
    )
)

echo [Winux] Instalando dependencias y PyInstaller...
".venv\Scripts\python.exe" -m pip install --upgrade pip
".venv\Scripts\python.exe" -m pip install setuptools -r requirements.txt pyinstaller
if errorlevel 1 (
    echo [Winux] ERROR al instalar dependencias.
    pause
    exit /b 1
)

set "PYTHONPATH=%~dp0src"
echo [Winux] Compilando dist\Winux.exe ...
".venv\Scripts\pyinstaller.exe" --noconfirm --clean winux.spec
if errorlevel 1 (
    echo [Winux] ERROR durante la compilacion de PyInstaller.
    pause
    exit /b 1
)

echo [Winux] Compilacion completada: dist\Winux.exe
pause
