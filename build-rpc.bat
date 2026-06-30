@echo off
setlocal EnableExtensions
title Pegalica RPC - build

set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"

cd /d "%ROOT%" || (
    echo [ERREUR] Impossible d'acceder a: %ROOT%
    pause
    exit /b 1
)

where cargo >nul 2>&1 || (
    echo [ERREUR] Rust / cargo requis: https://rustup.rs/
    pause
    exit /b 1
)

echo Arret de pegalica-rpc-app.exe si en cours (debloque la compilation)...
taskkill /F /IM pegalica-rpc-app.exe >nul 2>&1
timeout /t 1 /nobreak >nul

powershell -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\generate-icons.ps1"
if errorlevel 1 goto :fail

echo.
echo Compilation release...
echo La derniere etape peut prendre 1 a 3 minutes (optimisation LTO).
echo Ne fermez pas cette fenetre.
echo.

cargo build --release --manifest-path "%ROOT%\src-tauri\Cargo.toml"
if errorlevel 1 goto :fail

set "EXE=%ROOT%\target\release\pegalica-rpc-app.exe"
if not exist "%EXE%" (
    echo [ERREUR] Binaire introuvable apres compilation: %EXE%
    goto :fail
)

echo.
echo Build OK
echo Binaire: %EXE%
for %%A in ("%EXE%") do echo Taille: %%~zA octets - %%~tA
echo.
echo Installateur NSIS (optionnel, necessite cargo-tauri):
echo   cargo install tauri-cli --locked
echo   cargo tauri build --manifest-path src-tauri/Cargo.toml
echo.
pause
exit /b 0

:fail
echo.
echo [ERREUR] Build echoue.
echo Si le message indique "Acces refuse", fermez pegalica-rpc-app.exe puis relancez ce script.
echo.
pause
exit /b 1
