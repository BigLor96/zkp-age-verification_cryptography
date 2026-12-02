// Local "powers of tau" for the SIMULATION ONLY (single contributor = not a secure ceremony).
import * as snarkjs from "snarkjs";
import fs from "fs";
const power = parseInt(process.argv[2] || "16");
const t0 = Date.now();
const curve = await snarkjs.curves.getCurveFromName("bn128");
await snarkjs.powersOfTau.newAccumulator(curve, power, "build/pot_0.ptau");
await snarkjs.powersOfTau.contribute("build/pot_0.ptau", "build/pot_1.ptau", "sim", "simulation entropy " + Math.random());
await snarkjs.powersOfTau.preparePhase2("build/pot_1.ptau", `build/pot${power}_final.ptau`);
fs.unlinkSync("build/pot_0.ptau"); fs.unlinkSync("build/pot_1.ptau");
console.log(JSON.stringify({ power, seconds: (Date.now() - t0) / 1000, bytes: fs.statSync(`build/pot${power}_final.ptau`).size }));
process.exit(0);
