@echo off
REM Runs the S02b spike. Use this file, not the .ps1, so nothing depends on the execution policy.
REM
REM   run-spike-c.cmd                      one profile, the script prints by itself
REM   run-spike-c.cmd kasir struk          two profiles
REM   run-spike-c.cmd manual               YOU print by hand from Word or the browser,
REM                                         the script only watches. This is the path
REM                                         the product has to support, so it is the one
REM                                         that matters.
REM   run-spike-c.cmd kasir struk manual   two profiles, printed by hand
REM   run-spike-c.cmd browser              the page is printed through Microsoft Edge,
REM                                         the way a user does it. This is the path
REM                                         the product has to support.
REM   run-spike-c.cmd browser manual       both: the automatic page and a print by hand

setlocal
cd /d "%~dp0"

set PROFILE1=kasir
set PROFILE2=
set MANUAL=
set BROWSER=
if not "%~1"=="" set PROFILE1=%~1
if not "%~2"=="" set PROFILE2=%~2
if /i "%~1"=="manual" (
    set PROFILE1=kasir
    set PROFILE2=
    set MANUAL=-Manual
) else if /i "%~2"=="manual" (
    set MANUAL=-Manual
)
if /i "%~1"=="browser" (
    set PROFILE1=kasir
    set PROFILE2=
    set BROWSER=-Browser
) else if /i "%~2"=="browser" (
    set BROWSER=-Browser
)

REM the watcher has to run as the same user as the print, so it is started here
set SPOOL=%ProgramData%\RustyPrinter\client\spool

echo.
echo === rusty-printer S02b spike ===
echo the profile: %PROFILE1%
if not "%PROFILE2%"=="" echo the second profile: %PROFILE2%
echo.

REM Is this an administrator shell?  The printer install needs one.
net session >nul 2>&1
if errorlevel 1 (
    echo.
    echo THIS IS NOT AN ADMINISTRATOR SHELL.
    echo The printer install needs one. Right click the Command Prompt and choose
    echo "Run as administrator", then run this file again.
    echo.
    pause
    exit /b 1
)
echo the shell is an administrator one.
echo.

if not exist "spike_c.exe" (
    echo spike_c.exe is NOT HERE. Unzip the whole package.
    pause
    exit /b 1
)

powershell -NoProfile -ExecutionPolicy Bypass -File "run-spike-c.ps1" -ProfileId "%PROFILE1%" -SecondProfileId "%PROFILE2%" -SpoolRoot "%SPOOL%" -WatcherExe "%CD%\spike_c.exe" %MANUAL% %BROWSER%

echo.
echo the run is done. The result folder is:
echo    %CD%\result
echo.
pause
