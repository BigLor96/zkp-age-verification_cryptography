// Benchmark of SNARK back-ends on the age-verification circuits (Circom + snarkjs).
//   node bench.mjs setup  <circuit> <system>
//   node bench.mjs prove  <circuit> <system> <runs>
// circuit: age_commit | age_signed      system: groth16 | plonk | fflonk
import * as snarkjs from "snarkjs";
import { buildPoseidon, buildEddsa } from "circomlibjs";
import fs from "fs";
import { performance } from "perf_hooks";

const [mode, circuit, system, runsArg] = process.argv.slice(2);
const RUNS = parseInt(runsArg || "20");
const PTAU = "build/pot18_final.ptau";
const r1cs = `build/${circuit}.r1cs`;
const wasm = `build/${circuit}_js/${circuit}.wasm`;
const zkey = `build/${circuit}_${system}.zkey`;
const vkeyFile = `build/${circuit}_${system}_vkey.json`;
const api = snarkjs[system];

// ---- scenario (identical to the STARK benchmark) ---------------------------
const DOB = 20040517n;     // 17 May 2004
const CUTOFF = 20081129n;  // 29 Nov 2026 minus 18 years
const SALT = 0x1f3a9c5e77b24d108e6f0a1b2c3d4e5fn;
const NONCE = 123456789n;
// fresh random values for every measured run (reviewer: "satu input, salt & nonce tetap")
import { randomBytes, randomInt } from "crypto";
const rand128 = () => BigInt("0x" + randomBytes(16).toString("hex"));   // 128-bit salt
const randNonce = () => BigInt("0x" + randomBytes(31).toString("hex")); // < field size
function randAdultDob() { // a valid YYYYMMDD between 1950-01-01 and the cutoff
  for (;;) {
    const y = randomInt(1950, 2009), m = randomInt(1, 13), d = randomInt(1, 29);
    const v = BigInt(y * 10000 + m * 100 + d);
    if (v <= CUTOFF) return v;
  }
}

async function makeInput(dob, salt = SALT, nonce = NONCE) {
  const poseidon = await buildPoseidon();
  const F = poseidon.F;
  const M = poseidon([dob, salt]);
  if (circuit === "age_commit") {
    return { dob, salt, commitment: F.toObject(M), cutoff: CUTOFF, nonce };
  }
  const eddsa = await buildEddsa();
  const issuerKey = Buffer.from("0001020304050607080900010203040506070809000102030405060708090001", "hex");
  const pub = eddsa.prv2pub(issuerKey);
  const sig = eddsa.signPoseidon(issuerKey, M);
  return {
    dob, salt,
    R8x: F.toObject(sig.R8[0]), R8y: F.toObject(sig.R8[1]), S: sig.S,
    Ax: F.toObject(pub[0]), Ay: F.toObject(pub[1]),
    cutoff: CUTOFF, nonce,
  };
}

// size of the proof as a binary object (curve points + field elements)
function proofBytes(proof) {
  let g1 = 0, g2 = 0, fr = 0;
  for (const [k, v] of Object.entries(proof)) {
    if (k === "protocol" || k === "curve") continue;
    const visit = (x) => {
      if (typeof x === "string") fr++;
      else if (Array.isArray(x) && Array.isArray(x[0])) g2++;
      else if (Array.isArray(x)) g1++;
      else if (typeof x === "object") Object.values(x).forEach(visit);
    };
    visit(v);
  }
  return { g1, g2, fr, uncompressed: g1 * 64 + g2 * 128 + fr * 32, compressed: g1 * 32 + g2 * 64 + fr * 32 };
}
const q = (s, p) => s[Math.min(s.length - 1, Math.floor(p * (s.length - 1) + 0.5))];
const stat = (a) => { const s = [...a].sort((x, y) => x - y); return { median: q(s, 0.5), p25: q(s, 0.25), p75: q(s, 0.75), min: s[0], max: s[s.length - 1] }; };
const r3 = (x) => Math.round(x * 1000) / 1000;

if (mode === "setup") {
  const t0 = performance.now();
  if (system === "groth16") {
    // circuit-specific phase 2 (one local contribution: simulation only)
    await snarkjs.zKey.newZKey(r1cs, PTAU, zkey + ".0");
    await snarkjs.zKey.contribute(zkey + ".0", zkey, "sim", "simulation entropy " + Math.random());
    fs.unlinkSync(zkey + ".0");
  } else {
    await api.setup(r1cs, PTAU, zkey); // universal SRS, no circuit-specific ceremony
  }
  const setupMs = performance.now() - t0;
  const vkey = await snarkjs.zKey.exportVerificationKey(zkey);
  fs.writeFileSync(vkeyFile, JSON.stringify(vkey));
  console.log(JSON.stringify({ circuit, system, setup_ms: r3(setupMs), proving_key_bytes: fs.statSync(zkey).size,
    verification_key_json_bytes: fs.statSync(vkeyFile).size, peak_rss_mb: r3(process.resourceUsage().maxRSS / 1024) }));
  process.exit(0);
}

if (mode === "prove") {
  const vkey = JSON.parse(fs.readFileSync(vkeyFile));
  const tw = [], tp = [], tv = [];
  let proof, publicSignals;
  for (let i = 0; i < RUNS + 2; i++) {           // 2 warm-up runs are discarded
    const input = await makeInput(randAdultDob(), rand128(), randNonce()); // not timed
    const wt = { type: "mem" };
    let t = performance.now();
    await snarkjs.wtns.calculate(input, wasm, wt);
    const a = performance.now() - t;
    t = performance.now();
    ({ proof, publicSignals } = await api.prove(zkey, wt));
    const b = performance.now() - t;
    t = performance.now();
    const ok = await api.verify(vkey, publicSignals, proof);
    const c = performance.now() - t;
    if (!ok) throw new Error("valid proof rejected");
    if (i >= 2) { tw.push(a); tp.push(b); tv.push(c); }
  }
  // negative tests
  let underageRejected = false;
  try { await snarkjs.wtns.calculate(await makeInput(20100101n), wasm, { type: "mem" }); } catch (e) { underageRejected = true; }
  const tampered = [...publicSignals]; tampered[tampered.length - 1] = (BigInt(tampered[tampered.length - 1]) + 1n).toString();
  const replayRejected = !(await api.verify(vkey, tampered, proof));
  const tampered2 = [...publicSignals]; tampered2[0] = (BigInt(tampered2[0]) + 1n).toString();
  const wrongInputRejected = !(await api.verify(vkey, tampered2, proof));

  const info = await snarkjs.r1cs.info(r1cs);
  const out = {
    circuit, system, runs: RUNS,
    r1cs_constraints: info.nConstraints, public_inputs: publicSignals.length,
    witness_ms: stat(tw), prove_ms: stat(tp), verify_ms: stat(tv),
    proof_json_bytes: Buffer.byteLength(JSON.stringify(proof)),
    proof_binary: proofBytes(proof),
    public_inputs_bytes: publicSignals.length * 32,
    inputs_varied_per_run: true,
    peak_rss_mb: r3(process.resourceUsage().maxRSS / 1024),
    underage_rejected: underageRejected, replay_rejected: replayRejected, wrong_public_input_rejected: wrongInputRejected,
  };
  for (const k of ["witness_ms", "prove_ms", "verify_ms"]) for (const j in out[k]) out[k][j] = r3(out[k][j]);
  console.log(JSON.stringify(out));
  process.exit(0);
}
