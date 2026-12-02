pragma circom 2.1.6;

include "../node_modules/circomlib/circuits/poseidon.circom";
include "../node_modules/circomlib/circuits/comparators.circom";
include "../node_modules/circomlib/circuits/bitify.circom";

// Circuit A: "linkable" age predicate.
// The issuer signs the commitment C = Poseidon(dob, salt) outside the circuit.
// The holder proves: I know (dob, salt) that open C, and dob <= cutoff,
// where cutoff = (today - 18 years) encoded as the integer YYYYMMDD.
template AgeCommit(NBITS) {
    signal input dob;         // private: date of birth as YYYYMMDD
    signal input salt;        // private: blinding value
    signal input commitment;  // public: Poseidon(dob, salt), signed by the issuer
    signal input cutoff;      // public: latest date of birth that is already 18
    signal input nonce;       // public: verifier challenge (anti-replay)

    // dob must be a small non-negative integer, otherwise the comparison is meaningless
    component dobBits = Num2Bits(NBITS);
    dobBits.in <== dob;

    component h = Poseidon(2);
    h.inputs[0] <== dob;
    h.inputs[1] <== salt;
    commitment === h.out;

    component le = LessEqThan(NBITS);
    le.in[0] <== dob;
    le.in[1] <== cutoff;
    le.out === 1;

    // bind the nonce into the constraint system so the proof cannot be replayed
    signal nonceSq;
    nonceSq <== nonce * nonce;
}

component main {public [commitment, cutoff, nonce]} = AgeCommit(30);
