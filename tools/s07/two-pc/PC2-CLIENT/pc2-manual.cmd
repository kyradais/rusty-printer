@echo off
REM The run of PC2 where the print is done by a person.
REM
REM The window shows the name of the printer that is installed on PC2. The person prints
REM from the browser or from Word, with that printer, and the run sees the document come in
REM and goes on.
REM
REM The PIN is asked for once. The result is in the folder `result`, and the summary is in
REM `result\summary.txt`.
setlocal
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0pc2.ps1" -ManualPrint %*
echo.
echo The run is over. The window is kept open, so the words of the run can be read.
echo The summary is in result\summary.txt
pause
endlocal
