//! zk-STARK age predicate (AIR + FRI, Winterfell).
//!
//! Statement (same relation as circuit A in Circom):
//!   "I know (dob, salt) such that Rescue(dob, salt) = commitment and dob <= cutoff"
//! where dates are integers YYYYMMDD and cutoff = today - 18 years.
//!
//! Execution trace: 9 columns; the statement lives in rows 0..31
//!   col 0..3  Rescue state (rows 0..14 hash, then copied)
//!   col 4     d   = dob, constant on every row
//!   col 5     b   = bits of dob            (30 bits)
//!   col 6     a   = running sum of b * 2^i
//!   col 7     c   = bits of (cutoff - dob) (30 bits)
//!   col 8     e   = running sum of c * 2^i
//!
//! Two layouts:
//!   plain  - 32 rows. Winterfell does NOT add a zero-knowledge layer, so this proof
//!            leaks witness data (the constant dob column is opened at every query).
//!   masked - 128 rows: rows 32..127 are filled with fresh random values and every
//!            constraint is switched off there, so each column polynomial has 96
//!            random degrees of freedom and its 34 opened evaluations (queries + 2
//!            out-of-domain points) are independent of the witness. FRI and the
//!            constraint polynomial are still unmasked, so this is an estimate of the
//!            cost of hiding, not a full zero-knowledge proof.
use std::time::Instant;

use winterfell::{
    crypto::{hashers::Blake3_256, DefaultRandomCoin, MerkleTree},
    math::{fields::f128::BaseElement, FieldElement, StarkField, ToElements},
    matrix::ColMatrix,
    AcceptableOptions, Air, AirContext, Assertion, AuxRandElements, BatchingMethod,
    CompositionPoly, CompositionPolyTrace, ConstraintCompositionCoefficients,
    DefaultConstraintCommitment, DefaultConstraintEvaluator, DefaultTraceLde, EvaluationFrame,
    FieldExtension, PartitionOptions, Proof, ProofOptions, Prover, StarkDomain, TraceInfo,
    TracePolyTable, TraceTable, TransitionConstraintDegree,
};

mod peakmem;
mod rescue;
use peakmem::{peak_mb, quart};

const REAL: usize = 32; // rows that carry the statement
const NBITS: usize = 30; // range of dates / differences
const HASH_ROUNDS: usize = 14;
const WIDTH: usize = 9;
type H = Blake3_256<BaseElement>;

// ---------------------------------------------------------------- public inputs
#[derive(Clone)]
pub struct PublicInputs {
    pub commitment: [BaseElement; 2],
    pub cutoff: BaseElement,
    pub nonce: BaseElement,
}
impl ToElements<BaseElement> for PublicInputs {
    fn to_elements(&self) -> Vec<BaseElement> {
        vec![self.commitment[0], self.commitment[1], self.cutoff, self.nonce]
    }
}

// ---------------------------------------------------------------- AIR
pub struct AgeAir {
    context: AirContext<BaseElement>,
    pi: PublicInputs,
}

impl Air for AgeAir {
    type BaseField = BaseElement;
    type PublicInputs = PublicInputs;

    fn new(trace_info: TraceInfo, pi: PublicInputs, options: ProofOptions) -> Self {
        let n = trace_info.length();
        let cyc = |d| TransitionConstraintDegree::with_cycles(d, vec![n]);
        let degrees = vec![
            cyc(3), cyc(3), cyc(3), cyc(3), // 0-3 Rescue round / copy
            cyc(1),                         // 4   d stays constant
            cyc(1),                         // 5   d = dob on row 0
            cyc(2),                         // 6   b is a bit
            cyc(1),                         // 7   a accumulates b
            cyc(1),                         // 8   a = d on row 30
            cyc(2),                         // 9   c is a bit
            cyc(1),                         // 10  e accumulates c
            cyc(1),                         // 11  e = cutoff - d on row 30
        ];
        assert_eq!(WIDTH, trace_info.width());
        AgeAir { context: AirContext::new(trace_info, degrees, 6, options), pi }
    }

    fn context(&self) -> &AirContext<Self::BaseField> {
        &self.context
    }

    fn evaluate_transition<E: FieldElement + From<Self::BaseField>>(
        &self,
        frame: &EvaluationFrame<E>,
        periodic: &[E],
        result: &mut [E],
    ) {
        let cur = frame.current();
        let next = frame.next();
        let hash_flag = periodic[0]; // rows 0..13
        let copy_flag = periodic[1]; // rows 14..30
        let active = periodic[2]; // rows 0..30
        let first_flag = periodic[3]; // row 0
        let end_flag = periodic[4]; // row 30
        let pow2 = periodic[5]; // 2^row on rows 0..29, else 0
        let ark = &periodic[6..];

        // Rescue round on rows 0..13, plain copy on rows 14..30
        rescue::enforce_round(&mut result[0..4], &cur[0..4], &next[0..4], ark, hash_flag);
        for i in 0..4 {
            result[i] += copy_flag * (next[i] - cur[i]);
        }

        let (d, b, a, c, e) = (cur[4], cur[5], cur[6], cur[7], cur[8]);
        let cutoff = E::from(self.pi.cutoff);
        result[4] = active * (next[4] - d);
        result[5] = first_flag * (d - cur[0]);
        result[6] = active * (b * b - b);
        result[7] = active * (next[6] - a) - b * pow2;
        result[8] = end_flag * (a - d);
        result[9] = active * (c * c - c);
        result[10] = active * (next[8] - e) - c * pow2;
        result[11] = end_flag * (e - (cutoff - d));
    }

    fn get_assertions(&self) -> Vec<Assertion<Self::BaseField>> {
        vec![
            Assertion::single(2, 0, BaseElement::ZERO),
            Assertion::single(3, 0, BaseElement::ZERO),
            Assertion::single(0, HASH_ROUNDS, self.pi.commitment[0]),
            Assertion::single(1, HASH_ROUNDS, self.pi.commitment[1]),
            Assertion::single(6, 0, BaseElement::ZERO),
            Assertion::single(8, 0, BaseElement::ZERO),
        ]
    }

    fn get_periodic_column_values(&self) -> Vec<Vec<Self::BaseField>> {
        let n = self.trace_length();
        let mut hash_flag = vec![BaseElement::ZERO; n];
        let mut copy_flag = vec![BaseElement::ZERO; n];
        let mut active = vec![BaseElement::ZERO; n];
        let mut first_flag = vec![BaseElement::ZERO; n];
        let mut end_flag = vec![BaseElement::ZERO; n];
        let mut pow2 = vec![BaseElement::ZERO; n];
        for i in 0..REAL - 1 {
            active[i] = BaseElement::ONE;
            if i < HASH_ROUNDS {
                hash_flag[i] = BaseElement::ONE;
            } else {
                copy_flag[i] = BaseElement::ONE;
            }
        }
        first_flag[0] = BaseElement::ONE;
        end_flag[NBITS] = BaseElement::ONE;
        for i in 0..NBITS {
            pow2[i] = BaseElement::new(1u128 << i);
        }
        let mut cols = vec![hash_flag, copy_flag, active, first_flag, end_flag, pow2];
        for mut col in rescue::get_round_constants() {
            col.resize(n, BaseElement::ZERO); // 16 rows of constants, zero-padded
            cols.push(col);
        }
        cols
    }
}

// ---------------------------------------------------------------- prover
pub struct AgeProver {
    options: ProofOptions,
    pi: PublicInputs,
}

pub fn build_trace(dob: u128, salt: BaseElement, cutoff: u128, n: usize) -> TraceTable<BaseElement> {
    let mut cols = vec![vec![BaseElement::ZERO; n]; WIDTH];
    let mut state = [BaseElement::new(dob), salt, BaseElement::ZERO, BaseElement::ZERO];
    let d = BaseElement::new(dob);
    let diff = (BaseElement::new(cutoff) - d).as_int(); // wraps around if dob > cutoff
    let (mut a, mut e) = (BaseElement::ZERO, BaseElement::ZERO);
    for row in 0..REAL {
        for i in 0..4 {
            cols[i][row] = state[i];
        }
        let (b, c) = if row < NBITS { ((dob >> row) & 1, (diff >> row) & 1) } else { (0, 0) };
        cols[4][row] = d;
        cols[5][row] = BaseElement::new(b);
        cols[6][row] = a;
        cols[7][row] = BaseElement::new(c);
        cols[8][row] = e;
        if row < NBITS {
            a += BaseElement::new(b << row);
            e += BaseElement::new(c << row);
        }
        if row < HASH_ROUNDS {
            rescue::apply_round(&mut state, row);
        }
    }
    // masking rows: fresh randomness, no constraint is active here
    for col in cols.iter_mut() {
        let r: Vec<BaseElement> = rand_utils::rand_vector(n - REAL);
        col[REAL..].copy_from_slice(&r);
    }
    TraceTable::init(cols)
}

impl Prover for AgeProver {
    type BaseField = BaseElement;
    type Air = AgeAir;
    type Trace = TraceTable<BaseElement>;
    type HashFn = H;
    type VC = MerkleTree<H>;
    type RandomCoin = DefaultRandomCoin<H>;
    type TraceLde<E: FieldElement<BaseField = BaseElement>> = DefaultTraceLde<E, H, Self::VC>;
    type ConstraintCommitment<E: FieldElement<BaseField = BaseElement>> =
        DefaultConstraintCommitment<E, H, Self::VC>;
    type ConstraintEvaluator<'a, E: FieldElement<BaseField = BaseElement>> =
        DefaultConstraintEvaluator<'a, AgeAir, E>;

    fn get_pub_inputs(&self, _trace: &Self::Trace) -> PublicInputs {
        self.pi.clone()
    }
    fn options(&self) -> &ProofOptions {
        &self.options
    }
    fn new_trace_lde<E: FieldElement<BaseField = BaseElement>>(
        &self,
        trace_info: &TraceInfo,
        main_trace: &ColMatrix<BaseElement>,
        domain: &StarkDomain<BaseElement>,
        partition_option: PartitionOptions,
    ) -> (Self::TraceLde<E>, TracePolyTable<E>) {
        DefaultTraceLde::new(trace_info, main_trace, domain, partition_option)
    }
    fn new_evaluator<'a, E: FieldElement<BaseField = BaseElement>>(
        &self,
        air: &'a AgeAir,
        aux_rand_elements: Option<AuxRandElements<E>>,
        composition_coefficients: ConstraintCompositionCoefficients<E>,
    ) -> Self::ConstraintEvaluator<'a, E> {
        DefaultConstraintEvaluator::new(air, aux_rand_elements, composition_coefficients)
    }
    fn build_constraint_commitment<E: FieldElement<BaseField = BaseElement>>(
        &self,
        composition_poly_trace: CompositionPolyTrace<E>,
        num_constraint_composition_columns: usize,
        domain: &StarkDomain<BaseElement>,
        partition_options: PartitionOptions,
    ) -> (Self::ConstraintCommitment<E>, CompositionPoly<E>) {
        DefaultConstraintCommitment::new(
            composition_poly_trace,
            num_constraint_composition_columns,
            domain,
            partition_options,
        )
    }
}

// ---------------------------------------------------------------- helpers
fn commit(dob: u128, salt: BaseElement) -> [BaseElement; 2] {
    let mut out = [BaseElement::ZERO; 2];
    rescue::hash([BaseElement::new(dob), salt], &mut out);
    out
}

fn prove(dob: u128, salt: BaseElement, pi: &PublicInputs, opt: &ProofOptions, n: usize) -> Option<Proof> {
    let trace = build_trace(dob, salt, pi.cutoff.as_int(), n);
    let prover = AgeProver { options: opt.clone(), pi: pi.clone() };
    // an invalid witness makes the prover panic or return an error
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| prover.prove(trace).ok())).ok().flatten()
}

fn verify(proof: Proof, pi: &PublicInputs) -> bool {
    let acceptable = AcceptableOptions::OptionSet(vec![proof.options().clone()]);
    winterfell::verify::<AgeAir, H, DefaultRandomCoin<H>, MerkleTree<H>>(proof, pi.clone(), &acceptable)
        .is_ok()
}

/// a random valid YYYYMMDD between 1950-01-01 and `max`
fn rand_dob(max: u128) -> u128 {
    loop {
        let r: Vec<BaseElement> = rand_utils::rand_vector(1);
        let x = r[0].as_int();
        let (y, m, d) = (1950 + (x % 60) as u128, 1 + ((x >> 8) % 12) as u128, 1 + ((x >> 16) % 28) as u128);
        let v = y * 10000 + m * 100 + d;
        if v <= max {
            return v;
        }
    }
}
fn rand_elem() -> BaseElement {
    rand_utils::rand_vector::<BaseElement>(1)[0]
}
fn is_date(v: u128) -> bool {
    let (y, m, d) = (v / 10000, (v / 100) % 100, v % 100);
    (1900..=2026).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)
}
/// Attack (reviewer c84): WITHOUT knowing the date of birth, read every 16-byte window of
/// the proof as a field element and keep the values that look like a date YYYYMMDD.
/// The most frequent one is the attacker's guess.
fn recover_dob(bytes: &[u8]) -> Option<u128> {
    let mut counts: std::collections::HashMap<u128, usize> = Default::default();
    for w in bytes.windows(16) {
        let v = u128::from_le_bytes(w.try_into().unwrap());
        if is_date(v) {
            *counts.entry(v).or_default() += 1;
        }
    }
    counts.into_iter().max_by_key(|(_, c)| *c).map(|(v, _)| v)
}

fn stats(v: &mut Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (v[v.len() / 2], v[0], v[v.len() - 1])
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let runs: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(30);
    let queries: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(32);
    let blowup: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(8);
    let grinding: u32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(16);
    let n: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(32);
    assert!(n == 32 || n >= queries + 2 + REAL, "not enough masking rows");

    // same scenario as the SNARK benchmark
    let dob: u128 = 20040517; // 17 May 2004
    let cutoff: u128 = 20081129; // 29 Nov 2026 minus 18 years
    let salt = BaseElement::new(0x1f3a_9c5e_77b2_4d10_8e6f_0a1b_2c3d_4e5f);
    let nonce = BaseElement::new(123456789);
    let pi = PublicInputs { commitment: commit(dob, salt), cutoff: BaseElement::new(cutoff), nonce };

    let opt = ProofOptions::new(
        queries, blowup, grinding, FieldExtension::None, 4, 7,
        BatchingMethod::Linear, BatchingMethod::Linear,
    );

    // warm-up + correctness
    let proof = prove(dob, salt, &pi, &opt, n).expect("valid witness must prove");
    let bytes = proof.to_bytes();
    let conj = proof.conjectured_security::<H>().bits();
    let proven = proof.proven_security::<H>();
    assert!(verify(Proof::from_bytes(&bytes).unwrap(), &pi));

    let (mut tp, mut tv, mut tt) = (vec![], vec![], vec![]);
    let mut sizes: Vec<f64> = vec![];
    for _ in 0..runs {
        // fresh date of birth, salt and nonce for every run (not timed)
        let (dob, salt) = (rand_dob(cutoff), rand_elem());
        let pi = PublicInputs { commitment: commit(dob, salt), cutoff: BaseElement::new(cutoff), nonce: rand_elem() };
        let t = Instant::now();
        let trace = build_trace(dob, salt, cutoff, n);
        tt.push(t.elapsed().as_secs_f64() * 1e3);
        let prover = AgeProver { options: opt.clone(), pi: pi.clone() };
        let t = Instant::now();
        let p = prover.prove(trace).unwrap();
        tp.push(t.elapsed().as_secs_f64() * 1e3);
        let b = p.to_bytes();
        sizes.push(b.len() as f64);
        let t = Instant::now();
        let ok = verify(Proof::from_bytes(&b).unwrap(), &pi);
        tv.push(t.elapsed().as_secs_f64() * 1e3);
        assert!(ok);
    }
    let (pm, p25, p75, pmin, pmax) = quart(&mut tp);
    let (vm, v25, v75, vmin, vmax) = quart(&mut tv);
    let (tm, _, _) = stats(&mut tt);

    // negative tests
    let minor = 20100101u128; // 16 years old
    let pi_minor = PublicInputs { commitment: commit(minor, salt), ..pi.clone() };
    let underage_rejected = match prove(minor, salt, &pi_minor, &opt, n) {
        None => true,
        Some(p) => !verify(p, &pi_minor),
    };
    let mut pi_bad = pi.clone();
    pi_bad.commitment[0] += BaseElement::ONE;
    let wrong_commitment_rejected = !verify(Proof::from_bytes(&bytes).unwrap(), &pi_bad);
    let mut pi_replay = pi.clone();
    pi_replay.nonce += BaseElement::ONE;
    let replay_rejected = !verify(Proof::from_bytes(&bytes).unwrap(), &pi_replay);
    let mut pi_cut = pi.clone();
    pi_cut.cutoff = BaseElement::new(20000101);
    let wrong_cutoff_rejected = !verify(Proof::from_bytes(&bytes).unwrap(), &pi_cut);

    // how many times does the date of birth appear verbatim (16-byte field element) in the proof?
    let needle = dob.to_le_bytes();
    let count_leaks = |b: &[u8]| b.windows(16).filter(|w| *w == &needle[..]).count();
    let leaks = count_leaks(&bytes);
    // recovery attack on 100 proofs of random, unknown dates of birth
    let trials = 100;
    let mut recovered = 0;
    for _ in 0..trials {
        let (d, sl) = (rand_dob(cutoff), rand_elem());
        let p = PublicInputs { commitment: commit(d, sl), cutoff: BaseElement::new(cutoff), nonce: rand_elem() };
        let b = prove(d, sl, &p, &opt, n).unwrap().to_bytes();
        if recover_dob(&b) == Some(d) {
            recovered += 1;
        }
    }
    println!("{{");
    println!("  \"dob_occurrences_in_proof_bytes\": {},", leaks);
    println!("  \"recovery_attack_trials\": {}, \"recovery_attack_success\": {},", trials, recovered);
    println!("  \"inputs_varied_per_run\": true, \"peak_rss_mb\": {:.1},", peak_mb());
    println!("  \"system\": \"winterfell-0.13.1 STARK (AIR+FRI, f128, Blake3-256)\",");
    println!("  \"layout\": \"{}\",", if n == 32 { "plain (no hiding)" } else { "masked (random rows)" });
    println!("  \"trace_rows\": {}, \"trace_cols\": {}, \"constraints\": 12,", n, WIDTH);
    println!("  \"queries\": {}, \"blowup\": {}, \"grinding_bits\": {},", queries, blowup, grinding);
    println!("  \"security_conjectured_bits\": {},", conj);
    println!("  \"security_proven_bits_unique_decoding\": {}, \"security_proven_bits_list_decoding\": {},", proven.udr_bits(), proven.ldr_bits());
    let (sm, smin, smax) = stats(&mut sizes);
    println!("  \"proof_bytes_median\": {}, \"proof_bytes_min\": {}, \"proof_bytes_max\": {},", sm, smin, smax);
    println!("  \"runs\": {},", runs);
    println!("  \"trace_ms_median\": {:.4},", tm);
    println!("  \"prove_ms_median\": {:.3}, \"prove_ms_p25\": {:.3}, \"prove_ms_p75\": {:.3}, \"prove_ms_min\": {:.3}, \"prove_ms_max\": {:.3},", pm, p25, p75, pmin, pmax);
    println!("  \"verify_ms_median\": {:.3}, \"verify_ms_p25\": {:.3}, \"verify_ms_p75\": {:.3}, \"verify_ms_min\": {:.3}, \"verify_ms_max\": {:.3},", vm, v25, v75, vmin, vmax);
    println!("  \"underage_rejected\": {}, \"wrong_commitment_rejected\": {}, \"replay_rejected\": {}, \"wrong_cutoff_rejected\": {}", underage_rejected, wrong_commitment_rejected, replay_rejected, wrong_cutoff_rejected);
    println!("}}");
}
