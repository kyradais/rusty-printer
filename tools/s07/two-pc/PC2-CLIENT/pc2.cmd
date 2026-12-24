@echo off
REM The client of the run of S07. Open this as an administrator.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0pc2.ps1" %*
pause
