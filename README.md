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
- **Circuit B** (`sim/circuits/age_signed.circom`, 8,670 constraints): additionally verifies the authorizer's (credential issuer's) EdDSA signature over `Poseidon(dob, salt)` inside the circuit, so presentations cannot be linked. Public inputs: authorizer public key, cutoff, nonce.
- **STARK** (`sim/stark/`): the Circuit A relation as an execution trace (32 rows x 9 columns, 12 transition constraints) with a Rescue hash. A *masked* layout pads the trace with random rows to hide the witness, because Winterfell does not add zero knowledge by itself.

Each back-end is also run against three negative tests: an under-age witness (born 1 January 2010), a modified commitment or public key, and a different nonce. The nonce is bound in both circuits by `nonceSq <== nonce * nonce`.

## Additional experiments

- **Random inputs**: snarkjs and STARK runs use a new random adult date of birth, 128-bit salt and nonce in every run (arkworks uses fixed inputs from `dump_inputs.mjs`).
- **Spread and memory**: every timing is reported as median and interquartile range (IQR); peak memory of each benchmark process is recorded.
- **FFLONK on Circuit B**: the universal setup is now 2^18 powers, large enough for FFLONK on Circuit B.
- **Tamper tests** (`sim/fuzz.mjs`): 1,000 valid Circuit A proofs are changed at one random digit, and every public input is increased by the field order. Groth16 and PLONK reject all of them; FFLONK accepts 27/1,000, all of which only change `evaluations.inv`, a helper value the snarkjs JavaScript verifier does not check.
- **Date-of-birth recovery attack** (`sim/stark`): without knowing the date of birth, read every 16-byte value of a STARK proof and keep the most frequent valid `YYYYMMDD`. It recovers the date of birth from 100/100 plain proofs and 0/100 masked proofs.
- **Statement-size sweep**: a chain of K hashes, `sim/circuits/chain.circom` (Poseidon, native Groth16, K = 2 ... 1,024) and `sim/stark/src/bin/sweep.rs` (Rescue, STARK, K = 2 ... 16,384), to see whether SNARK and STARK costs cross.

## Results

`sim/results/` holds the raw measurements and `sim/results/SUMMARY.txt` the tables used in the paper. They were measured on a laptop with an AMD Ryzen 7 8845HS (8 cores / 16 threads), 32 GB RAM, Windows 11, Node.js 24.13, Rust 1.100 and Circom 2.2.3.

## How to run (Windows)

Double-click, in order:

1. **`1_INSTALL_TOOLS.bat`**: installs Node.js, Rust, the Visual Studio C++ build tools and the Windows SDK with `winget`, and builds Circom 2.2.3 from source (anything already installed is skipped). Close the window when it finishes; if Rust was only just installed, run it once more to build Circom.
2. **`2_RUN_SIMULATION.bat`**: compiles the circuits, generates the setup, and runs every benchmark (about 45–60 minutes; the 2^18 universal setup is the slowest step).
3. **`3_SHOW_RESULTS.bat`**: opens `sim/results/SUMMARY.txt` with the machine details and the values for Tables II, III and IV of the paper.

Raw measurements are written to `sim/results/*.json`; errors go to `sim/results/run_log.txt`.

## How to run (Linux / macOS)

```bash
cd sim
npm install
mkdir -p build results
# needs circom 2.2.3:  cargo install --git https://github.com/iden3/circom --tag v2.2.3 circom
circom circuits/age_commit.circom --r1cs --wasm --sym -o build
circom circuits/age_signed.circom --r1cs --wasm --sym -o build
SWEEP="2 8 32 128 512 1024"
node make_chain.mjs $SWEEP
for k in $SWEEP; do circom circuits/gen/chain_$k.circom --r1cs --wasm -o build; done
node dump_inputs.mjs
node setup_ptau.mjs 18 > results/ptau.json          # slow

for c in age_commit age_signed; do for s in groth16 plonk fflonk; do
  node bench.mjs setup $c $s > results/setup_${c}_${s}.json
  node bench.mjs prove $c $s 30 > results/prove_${c}_${s}.json
done; done
for s in groth16 plonk fflonk; do node fuzz.mjs age_commit $s 1000 > results/fuzz_age_commit_$s.json; done

(cd arkgroth && cargo build --release \
  && ./target/release/age-ark-groth16 age_commit 30 > ../results/ark_age_commit.json \
  && ./target/release/age-ark-groth16 age_signed 30 > ../results/ark_age_signed.json \
  && for k in $SWEEP; do ./target/release/age-ark-groth16 chain_$k 10 > ../results/ark_chain_$k.json; done)

# STARK: <runs> <queries> <blowup> <grinding bits> <trace rows: 32 = plain, 128 = masked>
(cd stark && cargo build --release \
  && ./target/release/age-stark 1000 32 8 16 32  > ../results/stark_plain.json \
  && ./target/release/age-stark 1000 32 8 16 128 > ../results/stark_masked.json \
  && ./target/release/sweep 2 8 32 128 512 1024 4096 16384 > ../results/stark_sweep.jsonl)

node summarize.mjs results
```

## Repository layout

```
1_INSTALL_TOOLS.bat, 2_RUN_SIMULATION.bat, 3_SHOW_RESULTS.bat   one-click Windows scripts
sim/circuits/        Circom circuits A and B, and chain.circom for the size sweep
sim/make_chain.mjs   writes the chain_<K>.circom files for the size sweep
sim/fuzz.mjs         tamper and public-input malleability tests
sim/setup_ptau.mjs   local powers-of-tau (2^18)
sim/dump_inputs.mjs  writes identical inputs for the Rust prover
sim/bench.mjs        snarkjs benchmark: Groth16 / PLONK / FFLONK
sim/arkgroth/        native Groth16 (arkworks, ark-circom) on the same circuits
sim/stark/           STARK (Winterfell): AIR for the Circuit A relation, plain and masked layouts, DOB-recovery attack; src/bin/sweep.rs = size sweep
sim/results/         raw measurements and SUMMARY.txt (laptop run)
sim/summarize.mjs    turns the raw results into the paper's tables
```

## Notes

- The powers-of-tau file is generated locally with a single contribution. That is fine for a simulation, but it is **not** a secure ceremony.
- The masked STARK layout hides the opened trace values, but the FRI layers are not masked, so it is an estimate of the cost of hiding the witness, not a complete zk-STARK.
- `sim/stark/src/rescue.rs` is adapted from the Winterfell examples (MIT licence).
- The circuits are for study and have not been audited.
