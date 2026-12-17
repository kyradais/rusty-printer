@echo off
rem The run of PC2: the client of rusty-printer.
rem
rem The server of PC1 has to be running before this starts.
rem It asks for the address of PC1, for the PIN and for the id of the profile.
rem
rem The options can be given after the name of this file, for example:
rem   pc2.cmd -Address 192.168.1.10 -Pin 246810 -Profile 6f9630adf841ba96006413518872ff45
setlocal
set "HERE=%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%HERE%pc2.ps1" %*
echo.
echo the exit code is %ERRORLEVEL%
pause
