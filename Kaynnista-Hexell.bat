@echo off
rem Hexell Research - kaynnistys
rem   Kaynnista-Hexell.bat          avaa valmiin sovelluksen (rakentaa sen ensin, jos puuttuu)
rem   Kaynnista-Hexell.bat build    rakentaa sovelluksen uudelleen ja avaa sen
rem   Kaynnista-Hexell.bat dev      kehitystila (Vite + tauri dev, kuuma paivitys)
chcp 65001 >nul
setlocal
cd /d "%~dp0"

set "EXE=%~dp0target\release\hexel-research.exe"

if /i "%~1"=="dev" goto dev
if /i "%~1"=="build" goto build
if exist "%EXE%" goto run

:build
echo Rakennetaan Hexell Research...
where npm.cmd >nul 2>&1 || (echo VIRHE: Node.js / npm puuttuu. & goto fail)
where cargo >nul 2>&1 || (echo VIRHE: Rust / cargo puuttuu. & goto fail)
if not exist "apps\desktop\node_modules" (
    call npm.cmd --prefix apps/desktop ci || goto fail
)
call npm.cmd --prefix apps/desktop run build || goto fail
cargo build --release --locked -p hexel-research --features custom-protocol || goto fail

:run
echo Kaynnistetaan Hexell Research...
start "" "%EXE%"
exit /b 0

:dev
where npm.cmd >nul 2>&1 || (echo VIRHE: Node.js / npm puuttuu. & goto fail)
if not exist "apps\desktop\node_modules" (
    call npm.cmd --prefix apps/desktop ci || goto fail
)
call npm.cmd --prefix apps/desktop run tauri dev
exit /b %errorlevel%

:fail
echo.
echo Kaynnistys epaonnistui. Katso virheilmoitus ylta.
pause
exit /b 1
