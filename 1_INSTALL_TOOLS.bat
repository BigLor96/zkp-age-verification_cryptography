@echo off
title [1] Install tools for the ZKP simulation
cd /d "%~dp0"
echo ============================================================
echo  STEP 1 of 3 - Install the tools the simulation needs
echo  Node.js, Rust, and the Visual Studio C++ build tools.
echo  Anything already installed is skipped.
echo ============================================================
echo.

where winget >nul 2>nul
if errorlevel 1 goto :nowinget

echo --- Node.js ---
where node >nul 2>nul
if errorlevel 1 goto :installnode
node -v
echo Node.js is already installed.
goto :checkvs
:installnode
echo Installing Node.js LTS...
winget install -e --id OpenJS.NodeJS.LTS --accept-source-agreements --accept-package-agreements

:checkvs
echo.
echo --- Visual Studio C++ build tools, needed by Rust on Windows ---
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "VSFOUND="
if exist "%VSWHERE%" for /f "usebackq delims=" %%i in (`"%VSWHERE%" -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSFOUND=%%i"
if defined VSFOUND goto :vsok
echo Installing the C++ build tools. This is a big download, about 2 GB, and can take 10-20 minutes...
winget install -e --id Microsoft.VisualStudio.2022.BuildTools --accept-source-agreements --accept-package-agreements --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
goto :checkrust
:vsok
echo C++ build tools are already installed.

:checkrust
echo.
echo --- Rust ---
where cargo >nul 2>nul
if errorlevel 1 goto :installrust
cargo --version
echo Rust is already installed.
goto :done
:installrust
echo Installing Rust...
winget install -e --id Rustlang.Rustup --accept-source-agreements --accept-package-agreements

:done
echo.
echo ============================================================
echo  DONE. Close this window, then double-click
echo  2_RUN_SIMULATION.bat
echo  If something was just installed, Windows needs a fresh
echo  window to see it, so do close this one first.
echo ============================================================
pause
exit /b 0

:nowinget
echo winget was not found. Install "App Installer" from the Microsoft Store,
echo or install Node.js from nodejs.org and Rust from rustup.rs by hand.
pause
exit /b 1
