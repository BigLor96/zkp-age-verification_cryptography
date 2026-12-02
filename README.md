# zkp-age-verification_cryptography

Simulation code for the paper **"Analisis Perbandingan Implementasi zk-SNARK & zk-STARK untuk Verifikasi Usia Berbasis Kredensial e-Passport Tanpa Mengungkapkan Tanggal Lahir"** (Cryptography ARK 2434, Universitas Pelita Harapan, Kelompok 8).

A user proves that they are **at least 18 years old** without revealing their date of birth. The same statement is implemented with five zero-knowledge back-ends and measured on identical inputs.

| Back-end | Proof system | Setup | Runtime |
|---|---|---|---|
| snarkjs 0.7.6 | Groth16 | Trusted, per circuit | JS/WASM |
| snarkjs 0.7.6 | PLONK | Trusted, universal | JS/WASM |
| snarkjs 0.7.6 | FFLONK | Trusted, universal | JS/WASM |
| arkworks (ark-circom 0.6.0) | Groth16 | Trusted, per circuit | Native Rust |
| Winterfell 0.13.1 | STARK (AIR + FRI) | None | Native Rust |

## The statement

Dates are encoded as integers `YYYYMMDD`. "At least 18 on 29 November 2026" becomes `dob <= 20081129`.

- **Circuit A** (`sim/circuits/age_commit.circom`, 584 constraints): proves knowledge of `(dob, salt)` with `Poseidon(dob, salt) = C` and `dob <= cutoff`. Public inputs: commitment `C`, cutoff, nonce.
- **Circuit B** (`sim/circuits/age_signed.circom`, 8,670 constraints): additionally verifies the attester's EdDSA signature over `Poseidon(dob, salt)` inside the circuit, so presentations cannot be linked. Public inputs: attester public key, cutoff, nonce.
- **STARK** (`sim/stark/`): the Circuit A relation as an execution trace (32 rows x 9 columns, 12 transition constraints) with a Rescue hash. A *masked* layout pads the trace with random rows to hide the witness, because Winterfell does not add zero knowledge by itself.

Each back-end is also run against three negative tests: an under-age witness (born 1 January 2010), a modified commitment or public key, and a different nonce.

## How to run (Windows)

Double-click, in order:

1. **`1_INSTALL_TOOLS.bat`**: installs Node.js, Rust and the Visual Studio C++ build tools with `winget` (anything already installed is skipped). Close the window when it finishes.
2. **`2_RUN_SIMULATION.bat`**: compiles the circuits, generates the setup, and runs every benchmark (about 15–40 minutes; the universal setup is the slowest step).
3. **`3_SHOW_RESULTS.bat`**: opens `sim/results/SUMMARY.txt` with the machine details and the values for Tables II, III and IV of the paper.

Raw measurements are written to `sim/results/*.json`; errors go to `sim/results/run_log.txt`.

## How to run (Linux / macOS)

```bash
cd sim
npm install
mkdir -p build results
npx circom2 circuits/age_commit.circom --r1cs --wasm --sym -o build
npx circom2 circuits/age_signed.circom --r1cs --wasm --sym -o build
node setup_ptau.mjs 16 > results/ptau.json          # slow
node dump_inputs.mjs

for c in age_commit age_signed; do for s in groth16 plonk; do
  node bench.mjs setup $c $s > results/setup_${c}_${s}.json; done; done
node bench.mjs setup age_commit fflonk > results/setup_age_commit_fflonk.json

node bench.mjs prove age_commit groth16 30 > results/prove_age_commit_groth16.json
node bench.mjs prove age_commit plonk 30   > results/prove_age_commit_plonk.json
node bench.mjs prove age_commit fflonk 30  > results/prove_age_commit_fflonk.json
node bench.mjs prove age_signed groth16 30 > results/prove_age_signed_groth16.json
node bench.mjs prove age_signed plonk 10   > results/prove_age_signed_plonk.json

(cd arkgroth && cargo build --release \
  && ./target/release/age-ark-groth16 age_commit 30 > ../results/ark_age_commit.json \
  && ./target/release/age-ark-groth16 age_signed 30 > ../results/ark_age_signed.json)

# STARK: <runs> <queries> <blowup> <grinding bits> <trace rows: 32 = plain, 128 = masked>
(cd stark && cargo build --release \
  && ./target/release/age-stark 1000 32 8 16 32  > ../results/stark_plain.json \
  && ./target/release/age-stark 1000 32 8 16 128 > ../results/stark_masked.json)

node summarize.mjs results
```

## Repository layout

```
1_INSTALL_TOOLS.bat, 2_RUN_SIMULATION.bat, 3_SHOW_RESULTS.bat   one-click Windows scripts
sim/circuits/        Circom circuits A and B
sim/setup_ptau.mjs   local powers-of-tau (2^16)
sim/dump_inputs.mjs  writes identical inputs for the Rust prover
sim/bench.mjs        snarkjs benchmark: Groth16 / PLONK / FFLONK
sim/arkgroth/        native Groth16 (arkworks, ark-circom) on the same circuits
sim/stark/           STARK (Winterfell): AIR for the Circuit A relation, plain and masked layouts
sim/summarize.mjs    turns the raw results into the paper's tables
```

## Notes

- The powers-of-tau file is generated locally with a single contribution. That is fine for a simulation, but it is **not** a secure ceremony.
- The masked STARK layout hides the opened trace values, but the FRI layers are not masked, so it is an estimate of the cost of hiding the witness, not a complete zk-STARK.
- `sim/stark/src/rescue.rs` is adapted from the Winterfell examples (MIT licence).
- The circuits are for study and have not been audited.
