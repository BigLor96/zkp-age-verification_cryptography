// writes circuits/gen/chain_<K>.circom and build/input_chain_<K>.json for each K given
import fs from "fs";
fs.mkdirSync("circuits/gen", { recursive: true });
fs.mkdirSync("build", { recursive: true });
for (const k of process.argv.slice(2)) {
  fs.writeFileSync(`circuits/gen/chain_${k}.circom`,
    `pragma circom 2.1.6;\ninclude "../chain.circom";\ncomponent main = Chain(${k});\n`);
  fs.writeFileSync(`build/input_chain_${k}.json`, JSON.stringify({ x: "12345", y: "67890" }));
}
console.log("ok");
