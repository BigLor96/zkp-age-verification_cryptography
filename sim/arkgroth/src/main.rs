//! Native Groth16 (arkworks) on the same Circom circuits. This is the back-end family that
//! mobile toolkits such as mopro wrap for Circom circuits.
//!   age-ark-groth16 <circuit> <runs>
use std::{collections::BTreeMap, fs, time::Instant};

use ark_bn254::{Bn254, Fr};
use ark_circom::{CircomBuilder, CircomConfig};
use ark_crypto_primitives::snark::SNARK;
use ark_groth16::Groth16;
use ark_serialize::CanonicalSerialize;
use ark_std::rand::thread_rng;
use num_bigint::BigInt;

mod peakmem;
use peakmem::{peak_mb, quart};

type GrothBn = Groth16<Bn254>;

fn stats(v: &mut Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (v[v.len() / 2], v[0], v[v.len() - 1])
}

fn builder(circuit: &str, input: &BTreeMap<String, String>) -> CircomBuilder<Fr> {
    let cfg = CircomConfig::<Fr>::new(
        format!("../build/{c}_js/{c}.wasm", c = circuit),
        format!("../build/{c}.r1cs", c = circuit),
    )
    .unwrap();
    let mut b = CircomBuilder::new(cfg);
    for (k, v) in input {
        b.push_input(k, v.parse::<BigInt>().unwrap());
    }
    b
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let circuit = args[1].clone();
    let runs: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20);
    let input: BTreeMap<String, String> =
        serde_json::from_str(&fs::read_to_string(format!("../build/input_{}.json", circuit)).unwrap()).unwrap();

    let mut rng = thread_rng();
    let t = Instant::now();
    let b = builder(&circuit, &input);
    let load_ms = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    let params = GrothBn::generate_random_parameters_with_reduction(b.setup(), &mut rng).unwrap();
    let setup_ms = t.elapsed().as_secs_f64() * 1e3;
    let pvk = GrothBn::process_vk(&params.vk).unwrap();

    let (mut tw, mut tp, mut tv) = (vec![], vec![], vec![]);
    let mut proof_bytes = 0;
    let mut proof_bytes_unc = 0;
    let mut last = None;
    for i in 0..runs + 2 {
        let b = builder(&circuit, &input);
        let t = Instant::now();
        let circom = b.build().unwrap(); // witness generation
        let w = t.elapsed().as_secs_f64() * 1e3;
        let inputs = circom.get_public_inputs().unwrap();
        let t = Instant::now();
        let proof = GrothBn::prove(&params, circom, &mut rng).unwrap();
        let p = t.elapsed().as_secs_f64() * 1e3;
        let t = Instant::now();
        let ok = GrothBn::verify_with_processed_vk(&pvk, &inputs, &proof).unwrap();
        let v = t.elapsed().as_secs_f64() * 1e3;
        assert!(ok);
        proof_bytes = proof.compressed_size();
        proof_bytes_unc = proof.uncompressed_size();
        if i >= 2 {
            tw.push(w);
            tp.push(p);
            tv.push(v);
        }
        last = Some((inputs, proof));
    }
    let (inputs, proof) = last.unwrap();
    let mut bad = inputs.clone();
    let n = bad.len();
    bad[n - 1] += Fr::from(1u64);
    let replay_rejected = !GrothBn::verify_with_processed_vk(&pvk, &bad, &proof).unwrap();

    let (wm, _, _) = stats(&mut tw);
    let (pm, p25, p75, pmin, pmax) = quart(&mut tp);
    let (vm, v25, v75, vmin, vmax) = quart(&mut tv);
    let mut pk = vec![];
    params.serialize_compressed(&mut pk).unwrap();
    let mut vk = vec![];
    params.vk.serialize_compressed(&mut vk).unwrap();
    println!(
        "{{\"circuit\":\"{}\",\"system\":\"arkworks groth16 (ark-circom 0.6.0, native Rust)\",\"runs\":{},\"public_inputs\":{},\"load_ms\":{:.1},\"setup_ms\":{:.1},\"proving_key_bytes\":{},\"verification_key_bytes\":{},\"witness_ms_median\":{:.3},\"prove_ms\":{{\"median\":{:.3},\"p25\":{:.3},\"p75\":{:.3},\"min\":{:.3},\"max\":{:.3}}},\"verify_ms\":{{\"median\":{:.3},\"p25\":{:.3},\"p75\":{:.3},\"min\":{:.3},\"max\":{:.3}}},\"proof_bytes_compressed\":{},\"proof_bytes_uncompressed\":{},\"replay_rejected\":{},\"peak_rss_mb\":{:.1}}}",
        circuit, runs, n, load_ms, setup_ms, pk.len(), vk.len(), wm, pm, p25, p75, pmin, pmax, vm, v25, v75, vmin, vmax, proof_bytes, proof_bytes_unc, replay_rejected, peak_mb()
    );
}
