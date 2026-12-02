@echo off
title [3] Simulation results
cd /d "%~dp0sim"
if not exist results\SUMMARY.txt goto :none
start "" notepad "results\SUMMARY.txt"
exit /b 0
:none
echo No results yet. Run 2_RUN_SIMULATION.bat first.
pause
