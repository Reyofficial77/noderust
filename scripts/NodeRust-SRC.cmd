@echo off
setlocal
set "SCRIPT_DIR=%~dp0"
set "REPO_ROOT=%SCRIPT_DIR%.."
if exist "%SCRIPT_DIR%node-rust-src.exe" (
    start "" "%SCRIPT_DIR%node-rust-src.exe" %*
    exit /b 0
)
if exist "%REPO_ROOT%\target\release\node-rust-src.exe" (
    start "" "%REPO_ROOT%\target\release\node-rust-src.exe" %*
    exit /b 0
)
powershell -ExecutionPolicy Bypass -File "%SCRIPT_DIR%noderust.ps1" src %*
exit /b %ERRORLEVEL%
