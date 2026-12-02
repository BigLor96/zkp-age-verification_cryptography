pragma circom 2.1.6;

include "../node_modules/circomlib/circuits/poseidon.circom";
include "../node_modules/circomlib/circuits/comparators.circom";
include "../node_modules/circomlib/circuits/bitify.circom";
include "../node_modules/circomlib/circuits/eddsaposeidon.circom";

// Circuit B: "unlinkable" age predicate.
// The issuer's EdDSA signature over M = Poseidon(dob, salt) is verified INSIDE the
// circuit, so neither the credential hash nor the signature is ever shown.
template AgeSigned(NBITS) {
    signal input dob;      // private
    signal input salt;     // private
    signal input R8x;      // private: issuer signature
    signal input R8y;      // private
    signal input S;        // private
    signal input Ax;       // public: issuer public key
    signal input Ay;       // public
    signal input cutoff;   // public
    signal input nonce;    // public

    component dobBits = Num2Bits(NBITS);
    dobBits.in <== dob;

    component h = Poseidon(2);
    h.inputs[0] <== dob;
    h.inputs[1] <== salt;

    component sig = EdDSAPoseidonVerifier();
    sig.enabled <== 1;
    sig.Ax <== Ax;
    sig.Ay <== Ay;
    sig.R8x <== R8x;
    sig.R8y <== R8y;
    sig.S <== S;
    sig.M <== h.out;

    component le = LessEqThan(NBITS);
    le.in[0] <== dob;
    le.in[1] <== cutoff;
    le.out === 1;

    signal nonceSq;
    nonceSq <== nonce * nonce;
}

component main {public [Ax, Ay, cutoff, nonce]} = AgeSigned(30);
