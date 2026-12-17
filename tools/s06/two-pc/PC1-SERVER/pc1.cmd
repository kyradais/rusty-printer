@echo off
rem The run of PC1: the server of rusty-printer.
rem
rem It has to run as administrator, because the printer of the test is made on a file port.
rem It asks for the PIN and for the address of this machine on the network.
rem
rem The server keeps running until this window is closed. Leave it open while PC2 runs.
setlocal
set "HERE=%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%HERE%pc1.ps1" %*
echo.
echo the exit code is %ERRORLEVEL%
pause
