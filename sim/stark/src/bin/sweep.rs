//! Statement-size sweep for the STARK (reviewer c52/c83: "where do SNARK and STARK cross?").
//! The statement is a chain of m Rescue permutations (16 trace rows each, so n = 16*m rows):
//!   "I know (x, y) such that Rescue^m(x, y, 0, 0) = out".
//! The SNARK side of the sweep is circuits/chain_<m>.circom (m Poseidon hashes), proven by arkworks.
//!   sweep <m1> <m2> ...   -> one JSON line per m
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

#[path = "../rescue.rs"]
mod rescue;
#[path = "../peakmem.rs"]
mod peakmem;

type H = Blake3_256<BaseElement>;

#[derive(Clone)]
struct Pi {
    seed: [BaseElement; 2],
    out: [BaseElement; 4],
}
impl ToElements<BaseElement> for Pi {
    fn to_elements(&self) -> Vec<BaseElement> {
        let mut v = self.seed.to_vec();
        v.extend_from_slice(&self.out);
        v
    }
}

struct ChainAir {
    context: AirContext<BaseElement>,
    pi: Pi,
}
impl Air for ChainAir {
    type BaseField = BaseElement;
    type PublicInputs = Pi;
    fn new(trace_info: TraceInfo, pi: Pi, options: ProofOptions) -> Self {
        let deg = vec![TransitionConstraintDegree::with_cycles(3, vec![16]); 4];
        ChainAir { context: AirContext::new(trace_info, deg, 8, options), pi }
    }
    fn context(&self) -> &AirContext<BaseElement> {
        &self.context
    }
    fn evaluate_transition<E: FieldElement + From<BaseElement>>(
        &self,
        frame: &EvaluationFrame<E>,
        periodic: &[E],
        result: &mut [E],
    ) {
        let (cur, next) = (frame.current(), frame.next());
        let flag = periodic[0];
        rescue::enforce_round(result, cur, next, &periodic[1..], flag);
        for i in 0..4 {
            result[i] += (E::ONE - flag) * (next[i] - cur[i]);
        }
    }
    fn get_assertions(&self) -> Vec<Assertion<BaseElement>> {
        let last = self.trace_length() - 1;
        let mut a = vec![
            Assertion::single(0, 0, self.pi.seed[0]),
            Assertion::single(1, 0, self.pi.seed[1]),
            Assertion::single(2, 0, BaseElement::ZERO),
            Assertion::single(3, 0, BaseElement::ZERO),
        ];
        for i in 0..4 {
            a.push(Assertion::single(i, last, self.pi.out[i]));
        }
        a
    }
    fn get_periodic_column_values(&self) -> Vec<Vec<BaseElement>> {
        let mut flag = vec![BaseElement::ONE; 16];
        flag[14] = BaseElement::ZERO;
        flag[15] = BaseElement::ZERO;
        let mut cols = vec![flag];
        cols.extend(rescue::get_round_constants());
        cols
    }
}

struct ChainProver {
    options: ProofOptions,
    pi: Pi,
}
impl Prover for ChainProver {
    type BaseField = BaseElement;
    type Air = ChainAir;
    type Trace = TraceTable<BaseElement>;
    type HashFn = H;
    type VC = MerkleTree<H>;
    type RandomCoin = DefaultRandomCoin<H>;
    type TraceLde<E: FieldElement<BaseField = BaseElement>> = DefaultTraceLde<E, H, Self::VC>;
    type ConstraintCommitment<E: FieldElement<BaseField = BaseElement>> =
        DefaultConstraintCommitment<E, H, Self::VC>;
    type ConstraintEvaluator<'a, E: FieldElement<BaseField = BaseElement>> =
        DefaultConstraintEvaluator<'a, ChainAir, E>;
    fn get_pub_inputs(&self, _t: &Self::Trace) -> Pi {
        self.pi.clone()
    }
    fn options(&self) -> &ProofOptions {
        &self.options
    }
    fn new_trace_lde<E: FieldElement<BaseField = BaseElement>>(
        &self,
        ti: &TraceInfo,
        mt: &ColMatrix<BaseElement>,
        d: &StarkDomain<BaseElement>,
        po: PartitionOptions,
    ) -> (Self::TraceLde<E>, TracePolyTable<E>) {
        DefaultTraceLde::new(ti, mt, d, po)
    }
    fn new_evaluator<'a, E: FieldElement<BaseField = BaseElement>>(
        &self,
        air: &'a ChainAir,
        aux: Option<AuxRandElements<E>>,
        cc: ConstraintCompositionCoefficients<E>,
    ) -> Self::ConstraintEvaluator<'a, E> {
        DefaultConstraintEvaluator::new(air, aux, cc)
    }
    fn build_constraint_commitment<E: FieldElement<BaseField = BaseElement>>(
        &self,
        cpt: CompositionPolyTrace<E>,
        n: usize,
        d: &StarkDomain<BaseElement>,
        po: PartitionOptions,
    ) -> (Self::ConstraintCommitment<E>, CompositionPoly<E>) {
        DefaultConstraintCommitment::new(cpt, n, d, po)
    }
}

fn trace(seed: [BaseElement; 2], m: usize) -> (TraceTable<BaseElement>, [BaseElement; 4]) {
    let n = 16 * m;
    let mut cols = vec![vec![BaseElement::ZERO; n]; 4];
    let mut s = [seed[0], seed[1], BaseElement::ZERO, BaseElement::ZERO];
    for row in 0..n {
        for i in 0..4 {
            cols[i][row] = s[i];
        }
        if row % 16 < 14 {
            rescue::apply_round(&mut s, row % 16);
        }
    }
    (TraceTable::init(cols), s)
}

fn main() {
    // same STARK parameters as the age benchmark (111-bit conjectured security)
    let opt = ProofOptions::new(32, 8, 16, FieldExtension::None, 4, 7, BatchingMethod::Linear, BatchingMethod::Linear);
    for m in std::env::args().skip(1).map(|a| a.parse::<usize>().unwrap()) {
        assert!(m.is_power_of_two() && m >= 2, "m must be a power of two >= 2");
        let runs = (30 * 64 / m).clamp(5, 30);
        let (mut tp, mut tv, mut sz) = (vec![], vec![], vec![]);
        for _ in 0..runs + 2 {
            let seed = [BaseElement::new(rand_num()), BaseElement::new(rand_num())];
            let (t, out) = trace(seed, m);
            let pi = Pi { seed, out };
            let prover = ChainProver { options: opt.clone(), pi: pi.clone() };
            let t0 = Instant::now();
            let p = prover.prove(t).unwrap();
            let pt = t0.elapsed().as_secs_f64() * 1e3;
            let b = p.to_bytes();
            let acc = AcceptableOptions::OptionSet(vec![opt.clone()]);
            let t0 = Instant::now();
            let ok = winterfell::verify::<ChainAir, H, DefaultRandomCoin<H>, MerkleTree<H>>(
                Proof::from_bytes(&b).unwrap(), pi, &acc).is_ok();
            let vt = t0.elapsed().as_secs_f64() * 1e3;
            assert!(ok);
            tp.push(pt);
            tv.push(vt);
            sz.push(b.len() as f64);
        }
        // drop the 2 warm-up runs
        let (mut tp, mut tv, mut sz) = (tp.split_off(2), tv.split_off(2), sz.split_off(2));
        let (pm, p25, p75, _, _) = peakmem::quart(&mut tp);
        let (vm, v25, v75, _, _) = peakmem::quart(&mut tv);
        let (sm, _, _, _, _) = peakmem::quart(&mut sz);
        println!(
            "{{\"system\":\"stark\",\"hashes\":{},\"trace_rows\":{},\"runs\":{},\"prove_ms\":{{\"median\":{:.3},\"p25\":{:.3},\"p75\":{:.3}}},\"verify_ms\":{{\"median\":{:.3},\"p25\":{:.3},\"p75\":{:.3}}},\"proof_bytes\":{},\"peak_rss_mb\":{:.1}}}",
            m, 16 * m, runs, pm, p25, p75, vm, v25, v75, sm, peakmem::peak_mb()
        );
    }
}

fn rand_num() -> u128 {
    rand_utils::rand_vector::<BaseElement>(1)[0].as_int() >> 8
}
