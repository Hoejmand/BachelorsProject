use crate::Circuit;
use super::*;
use ark_bls12_381::Fr;
use ark_ff::One;
use crate::circuit::{evaluate_circuit, Gate, Gatetype, Layer};
fn fr(n: u64) -> Fr {
    Fr::from(n)
}

#[test]
fn test_two_layer_hand_crafted() {
    // Build the circuit manually.
    // Middle layer: two Add gates
    //   gate 0: Add(input[0], input[1])  →  1 + 2 = 3
    //   gate 1: Add(input[2], input[3])  →  3 + 4 = 7
    let middle_layer: Layer = vec![
        Gate::new(Gatetype::Add, 0, 1),
        Gate::new(Gatetype::Add, 2, 3),
    ];

    // Output layer: one Mult gate.
    // Gate 0: Mult(middle[0], middle[1])  →  3 * 7 = 21
    let output_layer: Layer = vec![
        Gate::new(Gatetype::Mult, 0, 1),
    ];

    let circuit: Circuit = vec![output_layer, middle_layer];

    // Input: [1, 2, 3, 4]
    let input: Vec<Fr> = vec![fr(1), fr(2), fr(3), fr(4)];

    let evaluated = evaluate_circuit(&circuit, input);

    // --- Structural checks ---
    assert_eq!(evaluated.len(), 2, "Should have 2 evaluated layers");
    assert_eq!(evaluated[0].len(), 1, "Output layer should have 1 gate");
    assert_eq!(evaluated[1].len(), 2, "Middle layer should have 2 gates");

    // --- Value checks ---
    // Middle layer
    assert_eq!(evaluated[1][0], fr(3),  "Add(1,2) should be 3");
    assert_eq!(evaluated[1][1], fr(7),  "Add(3,4) should be 7");

    // Output layer
    assert_eq!(evaluated[0][0], fr(21), "Mult(3,7) should be 21");
}
