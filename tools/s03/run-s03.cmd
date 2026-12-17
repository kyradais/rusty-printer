@echo off
rem The manual test of the print backend. It needs administrator rights, because the printer
rem port has to be made. The execution policy is not touched: the script is called with
rem -ExecutionPolicy Bypass for this call only.
setlocal
set "HERE=%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%HERE%run-s03.ps1" %*
echo.
echo the exit code is %ERRORLEVEL%
pause
