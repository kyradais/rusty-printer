@echo off
rem The manual test of the client core (S06): discover, pair, send.
rem It needs administrator rights, because the printer port has to be made. The execution
rem policy is not touched: the script is called with -ExecutionPolicy Bypass for this call
rem only.
rem
rem The options are given to the script after the name of this file, for example:
rem   run-s06.cmd -Port 47631 -Pin 246810
setlocal
set "HERE=%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%HERE%run-s06.ps1" %*
echo.
echo the exit code is %ERRORLEVEL%
pause
