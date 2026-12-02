// Turns the raw result files into the numbers used in the paper's tables.
//   node summarize.mjs [resultsFolder]
import fs from "fs";
import os from "os";
import path from "path";
import { execSync } from "child_process";

const dir = process.argv[2] || "results";
const read = (name) => {
  const f = path.join(dir, name);
  if (!fs.existsSync(f)) return null;
  const raw = fs.readFileSync(f, "utf8").trim();
  try { return JSON.parse(raw); } catch {}
  const lines = raw.split(/\r?\n/).reverse();
  for (const l of lines) { try { if (l.trim().startsWith("{")) return JSON.parse(l); } catch {} }
  return null;
};
const sh = (c) => { try { return execSync(c, { stdio: ["ignore", "pipe", "ignore"] }).toString().trim(); } catch { return "not found"; } };
const n = (v, d = 2) => (v === undefined || v === null || Number.isNaN(v)) ? "n/a" : Number(v).toLocaleString("en-US", { maximumFractionDigits: d, minimumFractionDigits: 0 });
const pad = (s, w) => String(s).padEnd(w);
const row = (cells, widths) => cells.map((c, i) => pad(c, widths[i])).join(" | ");

const g = (o, ...keys) => keys.reduce((a, k) => (a == null ? undefined : a[k]), o);
const R = {
  ptau: read("ptau.json"),
  gA: read("prove_age_commit_groth16.json"), pA: read("prove_age_commit_plonk.json"), fA: read("prove_age_commit_fflonk.json"),
  gB: read("prove_age_signed_groth16.json"), pB: read("prove_age_signed_plonk.json"),
  aA: read("ark_age_commit.json"), aB: read("ark_age_signed.json"),
  sP: read("stark_plain.json"), sM: read("stark_masked.json"),
  setGA: read("setup_age_commit_groth16.json"), setPA: read("setup_age_commit_plonk.json"), setFA: read("setup_age_commit_fflonk.json"),
  setGB: read("setup_age_signed_groth16.json"), setPB: read("setup_age_signed_plonk.json"),
};

const out = [];
const p = (s = "") => out.push(s);
const cpu = os.cpus()[0]?.model?.trim() || "unknown";
p("ZKP AGE VERIFICATION SIMULATION - RESULTS SUMMARY");
p("Generated: " + new Date().toString());
p("");
p("MACHINE (for Section III-E, Experimental Setup)");
p(`  CPU:   ${cpu}, ${os.cpus().length} logical cores`);
p(`  RAM:   ${n(os.totalmem() / 2 ** 30, 1)} GB`);
p(`  OS:    ${os.type()} ${os.release()} (${os.arch()})`);
p(`  Node:  ${process.version}`);
p(`  Rust:  ${sh("rustc --version")}`);
p("");

const W = [22, 14, 12, 12];
p("TABLE II - Circuit A (" + (g(R.gA, "r1cs_constraints") ?? 584) + " constraints; STARK trace 32 x 9)   [median times]");
p(row(["Back-end", "Proof (bytes)", "Prove (ms)", "Verify (ms)"], W));
p(row(["Groth16, snarkjs", n(g(R.gA, "proof_binary", "compressed"), 0), n(g(R.gA, "prove_ms", "median")), n(g(R.gA, "verify_ms", "median"))], W));
p(row(["PLONK, snarkjs", n(g(R.pA, "proof_binary", "compressed"), 0), n(g(R.pA, "prove_ms", "median")), n(g(R.pA, "verify_ms", "median"))], W));
p(row(["FFLONK, snarkjs", n(g(R.fA, "proof_binary", "compressed"), 0), n(g(R.fA, "prove_ms", "median")), n(g(R.fA, "verify_ms", "median"))], W));
p(row(["Groth16, arkworks", n(g(R.aA, "proof_bytes_compressed"), 0), n(g(R.aA, "prove_ms", "median")), n(g(R.aA, "verify_ms", "median"))], W));
p(row(["STARK, plain", n(g(R.sP, "proof_bytes_median"), 0), n(g(R.sP, "prove_ms_median")), n(g(R.sP, "verify_ms_median"))], W));
p(row(["STARK, masked", n(g(R.sM, "proof_bytes_median"), 0), n(g(R.sM, "prove_ms_median")), n(g(R.sM, "verify_ms_median"))], W));
p("");
p("TABLE III - Circuit B (" + (g(R.gB, "r1cs_constraints") ?? 8670) + " constraints)   [median times]");
p(row(["Back-end", "Proof (bytes)", "Prove (ms)", "Verify (ms)"], W));
p(row(["Groth16, snarkjs", n(g(R.gB, "proof_binary", "compressed"), 0), n(g(R.gB, "prove_ms", "median")), n(g(R.gB, "verify_ms", "median"))], W));
p(row(["PLONK, snarkjs", n(g(R.pB, "proof_binary", "compressed"), 0), n(g(R.pB, "prove_ms", "median")), n(g(R.pB, "verify_ms", "median"))], W));
p(row(["Groth16, arkworks", n(g(R.aB, "proof_bytes_compressed"), 0), n(g(R.aB, "prove_ms", "median")), n(g(R.aB, "verify_ms", "median"))], W));
p("");
const kb = (b) => b == null ? "n/a" : (b >= 1e6 ? n(b / 1e6, 1) + " MB" : n(b / 1e3, 0) + " KB");
const sec = (ms) => ms == null ? "n/a" : n(ms / 1000, 2) + " s";
const W4 = [34, 22, 22];
p("TABLE IV - Setup time and proving-key size (Circuit A / Circuit B)");
p(row(["Back-end", "Setup", "Proving key"], W4));
p(row(["Universal string 2^16 (snarkjs)", R.ptau ? n(R.ptau.seconds, 0) + " s" : "n/a (reused)", kb(g(R.ptau, "bytes"))], W4));
p(row(["Groth16, snarkjs", `${sec(g(R.setGA, "setup_ms"))} / ${sec(g(R.setGB, "setup_ms"))}`, `${kb(g(R.setGA, "proving_key_bytes"))} / ${kb(g(R.setGB, "proving_key_bytes"))}`], W4));
p(row(["PLONK, snarkjs", `${sec(g(R.setPA, "setup_ms"))} / ${sec(g(R.setPB, "setup_ms"))}`, `${kb(g(R.setPA, "proving_key_bytes"))} / ${kb(g(R.setPB, "proving_key_bytes"))}`], W4));
p(row(["FFLONK, snarkjs", `${sec(g(R.setFA, "setup_ms"))} / not run`, `${kb(g(R.setFA, "proving_key_bytes"))} / not run`], W4));
p(row(["Groth16, arkworks", `${sec(g(R.aA, "setup_ms"))} / ${sec(g(R.aB, "setup_ms"))}`, `${kb(g(R.aA, "proving_key_bytes"))} / ${kb(g(R.aB, "proving_key_bytes"))}`], W4));
p(row(["STARK, Winterfell", "None", "None"], W4));
p("");

const ratio = (a, b, d = 1) => (a && b) ? n(a / b, d) + "x" : "n/a";
p("OTHER NUMBERS USED IN THE TEXT");
p(`  STARK plain proof vs Groth16 proof:      ${ratio(g(R.sP, "proof_bytes_median"), g(R.gA, "proof_binary", "compressed"), 0)} larger`);
p(`  Masked STARK proof size range:           ${n(g(R.sM, "proof_bytes_min"), 0)} - ${n(g(R.sM, "proof_bytes_max"), 0)} bytes`);
p(`  Masked STARK prove time range:           ${n(g(R.sM, "prove_ms_min"))} - ${n(g(R.sM, "prove_ms_max"))} ms`);
p(`  Masked vs plain STARK: proof +${(g(R.sM,"proof_bytes_median") && g(R.sP,"proof_bytes_median")) ? n((g(R.sM,"proof_bytes_median")/g(R.sP,"proof_bytes_median")-1)*100,0) : "n/a"}%, proving ${ratio(g(R.sM, "prove_ms_median"), g(R.sP, "prove_ms_median"))}`);
p(`  Groth16 prove, snarkjs vs arkworks:      A ${ratio(g(R.gA, "prove_ms", "median"), g(R.aA, "prove_ms", "median"))}   B ${ratio(g(R.gB, "prove_ms", "median"), g(R.aB, "prove_ms", "median"))} faster in arkworks`);
p(`  Groth16 verify, snarkjs vs arkworks:     A ${ratio(g(R.gA, "verify_ms", "median"), g(R.aA, "verify_ms", "median"))}   B ${ratio(g(R.gB, "verify_ms", "median"), g(R.aB, "verify_ms", "median"))} faster in arkworks`);
p(`  PLONK vs Groth16 prove (snarkjs):        A ${ratio(g(R.pA, "prove_ms", "median"), g(R.gA, "prove_ms", "median"))}   B ${ratio(g(R.pB, "prove_ms", "median"), g(R.gB, "prove_ms", "median"))} slower`);
p(`  Circuit B vs A Groth16 prove growth:     snarkjs ${ratio(g(R.gB, "prove_ms", "median"), g(R.gA, "prove_ms", "median"))}   arkworks ${ratio(g(R.aB, "prove_ms", "median"), g(R.aA, "prove_ms", "median"))}`);
p(`  Witness generation (A): snarkjs ${n(g(R.gA, "witness_ms", "median"))} ms, arkworks ${n(g(R.aA, "witness_ms_median"))} ms, STARK trace ${n(g(R.sP, "trace_ms_median"), 3)} ms`);
p(`  Witness generation (B): snarkjs ${n(g(R.gB, "witness_ms", "median"))} ms, arkworks ${n(g(R.aB, "witness_ms_median"))} ms`);
p(`  Full native presentation (B): ${n((g(R.aB, "witness_ms_median") || 0) + (g(R.aB, "prove_ms", "median") || 0), 0)} ms compute, ${n(g(R.aB, "verify_ms", "median"))} ms verify`);
p(`  Date of birth found in proof bytes:      plain ${g(R.sP, "dob_occurrences_in_proof_bytes") ?? "n/a"} times, masked ${g(R.sM, "dob_occurrences_in_proof_bytes") ?? "n/a"} times`);
p(`  STARK conjectured security:              ${g(R.sP, "security_conjectured_bits") ?? "n/a"} bits`);
p("");
p("NEGATIVE TESTS (all should be true)");
const neg = [
  ["snarkjs Groth16 A", R.gA, ["underage_rejected", "replay_rejected", "wrong_public_input_rejected"]],
  ["snarkjs PLONK A", R.pA, ["underage_rejected", "replay_rejected", "wrong_public_input_rejected"]],
  ["snarkjs FFLONK A", R.fA, ["underage_rejected", "replay_rejected", "wrong_public_input_rejected"]],
  ["snarkjs Groth16 B", R.gB, ["underage_rejected", "replay_rejected", "wrong_public_input_rejected"]],
  ["snarkjs PLONK B", R.pB, ["underage_rejected", "replay_rejected", "wrong_public_input_rejected"]],
  ["arkworks A / B", R.aA && R.aB ? { replay_rejected: R.aA.replay_rejected && R.aB.replay_rejected } : null, ["replay_rejected"]],
  ["STARK plain", R.sP, ["underage_rejected", "wrong_commitment_rejected", "replay_rejected", "wrong_cutoff_rejected"]],
  ["STARK masked", R.sM, ["underage_rejected", "wrong_commitment_rejected", "replay_rejected", "wrong_cutoff_rejected"]],
];
for (const [name, o, ks] of neg) p(`  ${pad(name, 20)} ${o ? ks.map((k) => `${k}=${o[k]}`).join("  ") : "MISSING (step failed or not run)"}`);
const missing = Object.entries(R).filter(([, v]) => !v).map(([k]) => k);
p("");
p(missing.length ? "MISSING RESULTS: " + missing.join(", ") + "  -> check results\\run_log.txt" : "All results present.");

const text = out.join("\r\n");
fs.writeFileSync(path.join(dir, "SUMMARY.txt"), text);
console.log(text);
