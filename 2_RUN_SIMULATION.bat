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
where circom >nul 2>nul
if errorlevel 1 goto :nocircom
where rustup >nul 2>nul
if not errorlevel 1 rustup default stable >nul 2>nul

rem statement-size sweep: number of chained hashes (SNARK side stops earlier, setup grows fast)
set "SWEEP_SNARK=2 8 32 128 512 1024"
set "SWEEP_STARK=2 8 32 128 512 1024 4096 16384"
if not exist results mkdir results
if not exist build mkdir build
echo Started %date% %time% > "%LOG%"

echo [1/7] Installing JavaScript packages...
call npm install --no-fund --no-audit >> "%LOG%" 2>&1
if errorlevel 1 goto :fail

echo [2/7] Compiling Circuit A, Circuit B and the size-sweep circuits with Circom...
circom circuits/age_commit.circom --r1cs --wasm --sym -o build >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
circom circuits/age_signed.circom --r1cs --wasm --sym -o build >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
node make_chain.mjs %SWEEP_SNARK% >> "%LOG%" 2>&1
for %%K in (%SWEEP_SNARK%) do circom circuits/gen/chain_%%K.circom --r1cs --wasm -o build >> "%LOG%" 2>&1
node dump_inputs.mjs >> "%LOG%" 2>&1
if errorlevel 1 goto :fail

echo [3/7] Generating the universal setup (2^18, big enough for FFLONK on Circuit B). SLOWEST STEP, about 15-40 minutes...
if exist build\pot18_final.ptau goto :ptaudone
node setup_ptau.mjs 18 > results\ptau.json 2>> "%LOG%"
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
node bench.mjs setup age_signed fflonk  > results\setup_age_signed_fflonk.json 2>> "%LOG%"

echo [5/7] Measuring snarkjs: Groth16, PLONK, FFLONK. About 2-5 minutes...
node bench.mjs prove age_commit groth16 30 > results\prove_age_commit_groth16.json 2>> "%LOG%"
node bench.mjs prove age_commit plonk 30   > results\prove_age_commit_plonk.json 2>> "%LOG%"
node bench.mjs prove age_commit fflonk 30  > results\prove_age_commit_fflonk.json 2>> "%LOG%"
node bench.mjs prove age_signed groth16 30 > results\prove_age_signed_groth16.json 2>> "%LOG%"
node bench.mjs prove age_signed plonk 30   > results\prove_age_signed_plonk.json 2>> "%LOG%"
node bench.mjs prove age_signed fflonk 30  > results\prove_age_signed_fflonk.json 2>> "%LOG%"
echo       extra negative tests: tampered proofs and public-input malleability...
for %%S in (groth16 plonk fflonk) do node fuzz.mjs age_commit %%S 1000 > results\fuzz_age_commit_%%S.json 2>> "%LOG%"

echo [6/7] Building and measuring native Groth16 with arkworks. First build takes 3-10 minutes...
pushd arkgroth
cargo build --release >> "%LOG%" 2>&1
if errorlevel 1 goto :arkfail
target\release\age-ark-groth16.exe age_commit 30 > ..\results\ark_age_commit.json 2>> "%LOG%"
target\release\age-ark-groth16.exe age_signed 30 > ..\results\ark_age_signed.json 2>> "%LOG%"
echo       size sweep, native Groth16...
for %%K in (%SWEEP_SNARK%) do target\release\age-ark-groth16.exe chain_%%K 10 > ..\results\ark_chain_%%K.json 2>> "%LOG%"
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
echo       size sweep, STARK...
target\release\sweep.exe %SWEEP_STARK% > ..\results\stark_sweep.jsonl 2>> "%LOG%"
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
:nocircom
echo Circom was not found. Install it with:  cargo install --git https://github.com/iden3/circom --tag v2.2.3 circom
pause
exit /b 1
:norust
echo Rust was not found. Run 1_INSTALL_TOOLS.bat first, then open a NEW window.
pause
exit /b 1
