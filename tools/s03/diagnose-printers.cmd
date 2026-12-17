@echo off
rem What the machine knows about its printers. This one only reads, it changes nothing.
rem It writes printer-info.txt in the result folder.
setlocal
set "HERE=%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%HERE%diagnose-printers.ps1" %*
echo.
echo the report is in the result folder: printer-info.txt
pause
