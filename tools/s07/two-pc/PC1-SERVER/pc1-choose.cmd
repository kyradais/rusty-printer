@echo off
REM The run of PC1 where the printer of the person is chosen.
REM
REM The window asks for the PIN, and then it shows the printers of the machine. The number of
REM the printer that the documents of PC2 are to be printed on is typed. Type 0 for the
REM printer of the test, that writes a PDF into a file.
REM
REM The printer of the person is used as it is. It is never taken away by this run.
REM
REM The server is stopped with the key S, or with the keys Ctrl+C. The result is in the
REM folder `result`, and the report is in `result\report.txt`.
setlocal
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0pc1.ps1" -ChoosePrinter %*
echo.
echo The run is over. The window is kept open, so the words of the run can be read.
echo The report is in result\report.txt
pause
endlocal
