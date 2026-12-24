@echo off
REM The server of the run of S07. Open this as an administrator.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0pc1.ps1" %*
pause
