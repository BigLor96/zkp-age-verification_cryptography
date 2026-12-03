pragma circom 2.1.6;
include "../node_modules/circomlib/circuits/poseidon.circom";

// Statement-size sweep (SNARK side): "I know (x, y) such that Poseidon^K chained from (x, y) = out".
// Same shape as the STARK sweep (a chain of K hashes), used to find where SNARK and STARK cross.
template Chain(K) {
    signal input x;     // private
    signal input y;     // private
    signal output out;  // public
    component h[K];
    for (var i = 0; i < K; i++) {
        h[i] = Poseidon(2);
        if (i == 0) { h[i].inputs[0] <== x; } else { h[i].inputs[0] <== h[i - 1].out; }
        h[i].inputs[1] <== y;
    }
    out <== h[K - 1].out;
}
