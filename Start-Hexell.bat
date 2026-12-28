@echo off
rem Hexell Research - launcher
rem   Start-Hexell.bat          opens the finished application (builds it first if it is missing)
rem   Start-Hexell.bat build    rebuilds the application and opens it
rem   Start-Hexell.bat dev      development mode (Vite + tauri dev, hot reload)
chcp 65001 >nul
setlocal
cd /d "%~dp0"

set "EXE=%~dp0target\release\hexel-research.exe"

if /i "%~1"=="dev" goto dev
if /i "%~1"=="build" goto build
if exist "%EXE%" goto run

:build
echo Building Hexell Research...
where npm.cmd >nul 2>&1 || (echo ERROR: Node.js / npm is missing. & goto fail)
where cargo >nul 2>&1 || (echo ERROR: Rust / cargo is missing. & goto fail)
if not exist "apps\desktop\node_modules" (
    call npm.cmd --prefix apps/desktop ci || goto fail
)
call npm.cmd --prefix apps/desktop run build || goto fail
cargo build --release --locked -p hexel-research --features custom-protocol || goto fail

:run
echo Starting Hexell Research...
start "" "%EXE%"
exit /b 0

:dev
where npm.cmd >nul 2>&1 || (echo ERROR: Node.js / npm is missing. & goto fail)
if not exist "apps\desktop\node_modules" (
    call npm.cmd --prefix apps/desktop ci || goto fail
)
call npm.cmd --prefix apps/desktop run tauri dev
exit /b %errorlevel%

:fail
echo.
echo Launch failed. See the error message above.
pause
exit /b 1
