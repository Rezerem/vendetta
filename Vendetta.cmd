@echo off
rem Opens the game in a window of its own (see tools\windows.py).
cd /d "%~dp0"
set "PY=%LOCALAPPDATA%\Programs\Python\Python313\python.exe"
if not exist "%PY%" set "PY=py"
"%PY%" tools\windows.py play
if errorlevel 1 pause
