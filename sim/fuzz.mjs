// Extra negative tests (reviewer c67): random proof tampering + public-input malleability.
//   node fuzz.mjs <circuit> <system> <trials>
import * as snarkjs from "snarkjs";
import { buildPoseidon } from "circomlibjs";
import { randomInt } from "crypto";
import fs from "fs";
const [circuit, system, trialsArg] = process.argv.slice(2);
const TRIALS = parseInt(trialsArg || "1000");
const api = snarkjs[system];
const zkey = `build/${circuit}_${system}.zkey`;
const vkey = JSON.parse(fs.readFileSync(`build/${circuit}_${system}_vkey.json`));
const input = JSON.parse(fs.readFileSync(`build/input_${circuit}.json`));
const { proof, publicSignals } = await api.fullProve(input, `build/${circuit}_js/${circuit}.wasm`, zkey);
if (!(await api.verify(vkey, publicSignals, proof))) throw new Error("valid proof rejected");
const FR = 21888242871839275222246398275188217839906829936040115283281063406592049137217n;
// tamper: change one random decimal digit of one random number inside the proof
const nums = [];
const walk = (o, path) => { for (const [k, v] of Object.entries(o)) { if (typeof v === "string" && /^\d+$/.test(v)) nums.push([o, k]); else if (v && typeof v === "object") walk(v); } };
let accepted = 0, errors = 0;
for (let i = 0; i < TRIALS; i++) {
  const p = JSON.parse(JSON.stringify(proof)); nums.length = 0; walk(p);
  const [o, k] = nums[randomInt(nums.length)];
  const s = o[k]; const j = randomInt(s.length);
  let d = randomInt(10); if (String(d) === s[j]) d = (d + 1) % 10;
  o[k] = s.slice(0, j) + d + s.slice(j + 1);
  try { if (await api.verify(vkey, publicSignals, p)) accepted++; } catch { errors++; }
}
// malleability: public input + field order r
let malleable = 0;
for (let i = 0; i < publicSignals.length; i++) {
  const ps = [...publicSignals]; ps[i] = (BigInt(ps[i]) + FR).toString();
  try { if (await api.verify(vkey, ps, proof)) malleable++; } catch {}
}
console.log(JSON.stringify({ circuit, system, tamper_trials: TRIALS, tampered_accepted: accepted, tampered_threw: errors,
  malleability_trials: publicSignals.length, input_plus_r_accepted: malleable }));
process.exit(0);
