@echo off
REM The run of PC2 many times in a row.
REM
REM It runs the client three times, one after the other, and it says at the end how many of
REM them passed. The PIN is asked for once.
REM
REM The result of every turn is in a folder of its own under `result`, and the summary is in
REM `result\summary.txt`.
setlocal
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0pc2-repeat.ps1" %*
echo.
echo The run is over. The window is kept open, so the words of the run can be read.
echo The summary is in result\summary.txt and the verdicts are in result\verdicts.txt
pause
endlocal
