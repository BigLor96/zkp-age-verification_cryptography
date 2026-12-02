@echo off
title [2] Running the ZKP age verification simulation
cd /d "%~dp0sim"
set "LOG=%~dp0sim\results\run_log.txt"
echo ============================================================
echo  STEP 2 of 3 - Run the simulation
echo  Total time: about 15-40 minutes. Do not close this window.
echo  Plug in your charger so the laptop does not slow down.
echo ============================================================
echo.

where node >nul 2>nul
if errorlevel 1 goto :nonode
where cargo >nul 2>nul
if errorlevel 1 goto :norust
where rustup >nul 2>nul
if not errorlevel 1 rustup default stable >nul 2>nul

if not exist results mkdir results
if not exist build mkdir build
echo Started %date% %time% > "%LOG%"

echo [1/7] Installing JavaScript packages...
call npm install --no-fund --no-audit >> "%LOG%" 2>&1
if errorlevel 1 goto :fail

echo [2/7] Compiling Circuit A and Circuit B with Circom...
call npx circom2 circuits/age_commit.circom --r1cs --wasm --sym -o build >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
call npx circom2 circuits/age_signed.circom --r1cs --wasm --sym -o build >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
node dump_inputs.mjs >> "%LOG%" 2>&1
if errorlevel 1 goto :fail

echo [3/7] Generating the universal setup. SLOWEST STEP, about 10-25 minutes...
if exist build\pot16_final.ptau goto :ptaudone
node setup_ptau.mjs 16 > results\ptau.json 2>> "%LOG%"
if errorlevel 1 goto :fail
goto :ptauok
:ptaudone
echo       already done earlier, skipping.
:ptauok

echo [4/7] Creating proving keys for Groth16, PLONK and FFLONK...
node bench.mjs setup age_commit groth16 > results\setup_age_commit_groth16.json 2>> "%LOG%"
node bench.mjs setup age_commit plonk   > results\setup_age_commit_plonk.json 2>> "%LOG%"
node bench.mjs setup age_commit fflonk  > results\setup_age_commit_fflonk.json 2>> "%LOG%"
node bench.mjs setup age_signed groth16 > results\setup_age_signed_groth16.json 2>> "%LOG%"
node bench.mjs setup age_signed plonk   > results\setup_age_signed_plonk.json 2>> "%LOG%"

echo [5/7] Measuring snarkjs: Groth16, PLONK, FFLONK. About 2-5 minutes...
node bench.mjs prove age_commit groth16 30 > results\prove_age_commit_groth16.json 2>> "%LOG%"
node bench.mjs prove age_commit plonk 30   > results\prove_age_commit_plonk.json 2>> "%LOG%"
node bench.mjs prove age_commit fflonk 30  > results\prove_age_commit_fflonk.json 2>> "%LOG%"
node bench.mjs prove age_signed groth16 30 > results\prove_age_signed_groth16.json 2>> "%LOG%"
node bench.mjs prove age_signed plonk 10   > results\prove_age_signed_plonk.json 2>> "%LOG%"

echo [6/7] Building and measuring native Groth16 with arkworks. First build takes 3-10 minutes...
pushd arkgroth
cargo build --release >> "%LOG%" 2>&1
if errorlevel 1 goto :arkfail
target\release\age-ark-groth16.exe age_commit 30 > ..\results\ark_age_commit.json 2>> "%LOG%"
target\release\age-ark-groth16.exe age_signed 30 > ..\results\ark_age_signed.json 2>> "%LOG%"
goto :arkdone
:arkfail
echo       arkworks build FAILED - details in sim\results\run_log.txt. Continuing...
:arkdone
popd

echo [7/7] Building and measuring the STARK with Winterfell. First build takes 2-5 minutes...
pushd stark
cargo build --release >> "%LOG%" 2>&1
if errorlevel 1 goto :starkfail
target\release\age-stark.exe 1000 32 8 16 32  > ..\results\stark_plain.json 2>> "%LOG%"
target\release\age-stark.exe 1000 32 8 16 128 > ..\results\stark_masked.json 2>> "%LOG%"
goto :starkdone
:starkfail
echo       STARK build FAILED - details in sim\results\run_log.txt. Continuing...
:starkdone
popd

echo Finished %date% %time% >> "%LOG%"
echo.
node summarize.mjs results
echo.
echo ============================================================
echo  DONE. Your results are in  sim\results\SUMMARY.txt
echo  You can open them any time with 3_SHOW_RESULTS.bat
echo ============================================================
pause
exit /b 0

:fail
echo.
echo Something went wrong. The details are in sim\results\run_log.txt
pause
exit /b 1
:nonode
echo Node.js was not found. Run 1_INSTALL_TOOLS.bat first, then open a NEW window.
pause
exit /b 1
:norust
echo Rust was not found. Run 1_INSTALL_TOOLS.bat first, then open a NEW window.
pause
exit /b 1
