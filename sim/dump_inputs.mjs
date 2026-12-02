// writes the circuit inputs as JSON so that the native Rust prover uses identical values
import { buildPoseidon, buildEddsa } from "circomlibjs";
import fs from "fs";
const DOB = 20040517n, CUTOFF = 20081129n, SALT = 0x1f3a9c5e77b24d108e6f0a1b2c3d4e5fn, NONCE = 123456789n;
const poseidon = await buildPoseidon(); const F = poseidon.F; const M = poseidon([DOB, SALT]);
const s = (o) => JSON.stringify(Object.fromEntries(Object.entries(o).map(([k, v]) => [k, v.toString()])), null, 1);
fs.writeFileSync("build/input_age_commit.json", s({ dob: DOB, salt: SALT, commitment: F.toObject(M), cutoff: CUTOFF, nonce: NONCE }));
const eddsa = await buildEddsa();
const key = Buffer.from("0001020304050607080900010203040506070809000102030405060708090001", "hex");
const pub = eddsa.prv2pub(key); const sig = eddsa.signPoseidon(key, M);
fs.writeFileSync("build/input_age_signed.json", s({ dob: DOB, salt: SALT, R8x: F.toObject(sig.R8[0]), R8y: F.toObject(sig.R8[1]), S: sig.S, Ax: F.toObject(pub[0]), Ay: F.toObject(pub[1]), cutoff: CUTOFF, nonce: NONCE }));
console.log("ok"); process.exit(0);
