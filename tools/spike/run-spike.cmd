@echo off
REM S02 spike: one command. Right click, "Run as administrator", or just double click
REM and accept the administrator prompt.

setlocal
cd /d "%~dp0"

net session >nul 2>&1
if %errorlevel% neq 0 (
    echo.
    echo Requesting administrator rights...
    powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

REM The Microsoft IPP Class Driver sends a job only through the IPP port
REM monitor (ippmon.dll). When that file is missing the spooler throws the job
REM away without a word, so the stack is repaired before the run.
if not exist "%SystemRoot%\System32\ippmon.dll" (
    echo.
    echo The IPP port monitor is missing. Repairing the printing stack...
    echo This takes a while, because DISM and SFC are slow.
    echo.
    powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0repair-printing-components.ps1"
    echo.
)

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run-spike.ps1" %*
echo.
pause
