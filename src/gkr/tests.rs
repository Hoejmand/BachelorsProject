use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gkr::circuit::{
        add_i_MLE, convert_to_boolean_mapping, create_random_circuit, evaluate_circuit, mult_i_MLE,
        Gate, Gatetype, Layer,
    };
    use crate::gkr::prover::Prover;
    use crate::gkr::variate_polynomial::compute_MLE;
    use crate::gkr::verifier::Verifier;
    use ark_bls12_381::Fr;
    use ark_poly::{MultilinearExtension, Polynomial};
    use ark_std::UniformRand;
    use rand::thread_rng;
    fn fr(n: u64) -> Fr {
        Fr::from(n)
    }

    // ************ CIRCUIT TESTS  ************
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
        // gate 0: Mult(middle[0], middle[1])  →  3 * 7 = 21
        let output_layer: Layer = vec![Gate::new(Gatetype::Mult, 0, 1)];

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
        assert_eq!(evaluated[1][0], fr(3), "Add(1,2) should be 3");
        assert_eq!(evaluated[1][1], fr(7), "Add(3,4) should be 7");

        // Output layer
        assert_eq!(evaluated[0][0], fr(21), "Mult(3,7) should be 21");
    }

    // ************ VARIATE POLY TESTS  ************
    #[test]
    fn test_create_mle_two_vars() {
        // Creates some boolean function, which just maps all possibilities to values
        // This corresponds to some layer in the circuit, mapping to the values of the gates on the next layer
        let f = |input: &[u64]| -> Fr {
            match input {
                [0, 0] => Fr::from(3),
                [1, 0] => Fr::from(2),
                [0, 1] => Fr::from(1),
                [1, 1] => Fr::from(0),
                _ => panic!("Invalid input"),
            }
        };

        // The values we expect from the MLE evaluated on boolean outputs
        let expected = vec![
            Fr::from(3), // [0,0]
            Fr::from(2), // [1,0]
            Fr::from(1), // [0,1]
            Fr::from(0), // [1,1]
        ];

        let mle = compute_MLE(f, 2);
        let input = vec![Fr::from(2), Fr::from(-12)];
        let x = mle.evaluate(&input);

        println!("x = {}", x.to_string());

        assert_eq!(mle.evaluations, expected);
    }

    #[test]
    fn test_boolean_mapping() {
        let input = vec![
            Fr::from(10), // [0,0]
            Fr::from(20), // [1,0]
            Fr::from(30), // [0,1]
            Fr::from(40), // [1,1]
        ];

        let map = convert_to_boolean_mapping(input);
        let value1 = map(&[0, 0]);
        let value2 = map(&[1, 0]);
        let value3 = map(&[0, 1]);
        let value4 = map(&[1, 1]);
        println!("value1 = {:?}, value2 = {:?}", value1, value2);
    }

    #[test]
    fn test_add_and_mult_mle() {
        // Circuit layout (index 0 = output):
        // Layer 0 (output): [Mult(0,1)]
        // Layer 1 (middle): [Add(0,1), Add(2,3)]
        let layer_1: Layer = vec![
            Gate::new(Gatetype::Add, 0, 1),
            Gate::new(Gatetype::Add, 2, 3),
        ];
        let layer_0: Layer = vec![Gate::new(Gatetype::Mult, 0, 1)];

        let circuit: Circuit = vec![layer_0, layer_1];

        let add_mle = add_i_MLE::<Fr>(&circuit, 1, 4);
        // num_vars = 5: 1 bit for gate (a), 2 bits for left input (b), 2 bits for right input (c)
        assert_eq!(add_mle.num_vars, 5);

        // Gate 0: Add(0,1) -> a=0, b=0, c=1 -> expect 1
        let res_0 = add_mle.evaluate(&vec![fr(0), fr(0), fr(0), fr(1), fr(0)]);
        assert_eq!(res_0, fr(1));

        // Gate 1: Add(2,3) -> a=1, b=2, c=3
        // a=1 -> [1], b=2 -> [0,1] (LSB-first), c=3 -> [1,1] (LSB-first)
        let res_1 = add_mle.evaluate(&vec![fr(1), fr(0), fr(1), fr(1), fr(1)]);
        assert_eq!(res_1, fr(1));

        // Non-gates should evaluate to 0
        // Gate 0 does NOT connect (0,0)
        let res_2 = add_mle.evaluate(&vec![fr(0), fr(0), fr(0), fr(0), fr(0)]);
        assert_eq!(res_2, fr(0));

        // Noget i beregningen af num_vars virker ikke i alle cases

        // Testing for the mult gate
        let mult_mle = mult_i_MLE::<Fr>(&circuit, 0, circuit[0 + 1].len());
        // num_vars = 3: 1 bit for gate (a), 1 bit for left input (b), 1 bit for right input (c)
        assert_eq!(mult_mle.num_vars, 2);

        // Gate 0: Mult(0,1) -> a=0, b=0, c=1
        let res_3 = mult_mle.evaluate(&vec![fr(0), fr(1)]);
        assert_eq!(res_3, fr(1));

        // Gate 0: Mult(0,0) -> a=0, b=0, c=0
        // Should be 0
        let res_4 = mult_mle.evaluate(&vec![fr(0), fr(0)]);
        assert_eq!(res_4, fr(0));
    }

    #[test]
    fn test_add_and_mult_mle_2() {
        // Mixed add/mult layers
        let layer_2: Layer = vec![
            Gate::new(Gatetype::Add, 0, 1),
            Gate::new(Gatetype::Mult, 0, 2),
            Gate::new(Gatetype::Add, 0, 3),
        ];
        let layer_1: Layer = vec![
            Gate::new(Gatetype::Add, 0, 1),
            Gate::new(Gatetype::Mult, 1, 2),
        ];
        let layer_0: Layer = vec![Gate::new(Gatetype::Mult, 0, 1)];

        let circuit: Circuit = vec![layer_0, layer_1, layer_2];
        let input = vec![Fr::from(2), Fr::from(4), Fr::from(6), Fr::from(8)];

        let mult_mle_layer_2 = mult_i_MLE::<Fr>(&circuit, 2, input.len());
        let add_mle_layer_2 = add_i_MLE::<Fr>(&circuit, 2, input.len());

        // Layer 2 testing
        // Positive tests:
        assert_eq!(mult_mle_layer_2.num_vars, 6);
        assert_eq!(add_mle_layer_2.num_vars, 6);

        // Gate 0: Add(0,1) -> a=0, b=0, c=1
        let res_0 = add_mle_layer_2.evaluate(&vec![fr(0), fr(0), fr(0), fr(0), fr(1), fr(0)]);
        assert_eq!(res_0, fr(1));

        // Gate 1: Mult(0,2) -> a=1, b=0, c=2
        let res_1 = mult_mle_layer_2.evaluate(&vec![fr(1), fr(0), fr(0), fr(0), fr(0), fr(1)]);
        assert_eq!(res_1, fr(1));

        // Gate 2: Add(0,3) -> a=2, b=0, c=3
        let res_2 = add_mle_layer_2.evaluate(&vec![fr(0), fr(1), fr(0), fr(0), fr(1), fr(1)]);
        assert_eq!(res_2, fr(1));

        // Negative tests:
        // Wrong inputs
        // Gate 0: Add(2,1) -> a=0, b=2, c=1
        let res_3 = add_mle_layer_2.evaluate(&vec![fr(0), fr(0), fr(0), fr(1), fr(1), fr(0)]);
        assert_eq!(res_3, fr(0));

        // Gate 1: Mult(0,2) -> a=0, b=0, c=2
        // Wrong gate index
        let res_4 = add_mle_layer_2.evaluate(&vec![fr(0), fr(0), fr(0), fr(0), fr(0), fr(1)]);
        assert_eq!(res_4, fr(0));
    }

    #[test]
    fn test_run_gkr_protocol_on_input_layer_with_three_bits() {
        let circuit: Circuit = vec![vec![Gate::new(Gatetype::Add, 1, 6)]];
        let input: Vec<Fr> = vec![fr(3), fr(5), fr(8), fr(13), fr(21), fr(34), fr(55), fr(89)];

        let mut rng = thread_rng();
        let prover = Prover::new(circuit.clone(), input.clone());
        let layer_prover = prover.prove_layer(0, vec![]);
        assert_eq!(prover.evaluated_circuit[0][0], fr(60));
        assert_eq!(
            layer_prover.claimed_sum(),
            fr(60),
            "top-layer claim mismatch before verifier"
        );

        let result = run_gkr_protocol(circuit, input, &mut rng);

        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn test_run_optimized_gkr_protocol_on_input_layer_with_three_bits() {
        let circuit: Circuit = vec![vec![Gate::new(Gatetype::Add, 1, 6)]];
        let input: Vec<Fr> = vec![fr(3), fr(5), fr(8), fr(13), fr(21), fr(34), fr(55), fr(89)];

        let mut rng = thread_rng();
        let result = run_optimized_gkr_protocol(circuit, input, &mut rng);

        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn test_gkr_10_times() {
        let mut rng = thread_rng();
        let amount_of_tests = 10;

        for _ in 0..amount_of_tests {
            let depth = 10;
            let width = 10;

            let circuit_i = create_random_circuit(depth, width, &mut rng);
            let input = random_input(width, &mut rng);

            let circuit_evaluated = evaluate_circuit(&circuit_i, input.clone());

            let prover = Prover::new(circuit_i.clone(), input.clone());
            let layer_prover = prover.prove_layer(0, vec![]);

            assert_eq!(
                prover.evaluated_circuit, circuit_evaluated,
                "Prover evaluation mismatch with direct evaluation"
            );
            assert_eq!(
                layer_prover.claimed_sum(),
                circuit_evaluated[0][0],
                "Top layer claim mismatch"
            );

            let result = run_gkr_protocol(circuit_i, input, &mut rng);

            assert!(result.is_ok(), "{result:?}");
        }
    }

    #[test]
    fn test_optimized_gkr_10_times() {
        let mut rng = thread_rng();
        let amount_of_tests = 10;

        for _ in 0..amount_of_tests {
            let depth = 10;
            let width = 10;

            let circuit_i = create_random_circuit(depth, width, &mut rng);
            let input = random_input(width, &mut rng);

            let regular_result = run_gkr_protocol(circuit_i.clone(), input.clone(), &mut rng);
            let optimized_result = run_optimized_gkr_protocol(circuit_i, input, &mut rng);

            assert!(regular_result.is_ok(), "{regular_result:?}");
            assert!(optimized_result.is_ok(), "{optimized_result:?}");
        }
    }

    #[test]
    fn negative_test_gkr_10000_times() {
        let mut rng = thread_rng();
        let amount_of_tests = 10000;

        for _ in 0..amount_of_tests {
            let depth = 10;
            let width = 10;

            let circuit_i = create_random_circuit(depth, width, &mut rng);
            let input = random_input(width, &mut rng);

            let prover = Prover::new(circuit_i.clone(), input.clone());
            let verifier = Verifier::new(circuit_i.clone(), input.len());
            let mut layer_prover = prover.prove_layer(0, vec![]);
            let bad_claim = layer_prover.claimed_sum() + Fr::rand(&mut rng);

            assert!(
                verifier
                    .verify_layer(0, bad_claim, &[], &mut layer_prover, &mut rng)
                    .is_err(),
                "Verifier accepted a tampered top-layer claim"
            );
        }
    }

    /// Helper function to generate random field elements for your input layer
    fn random_input<R: Rng>(size: usize, rng: &mut R) -> Vec<Fr> {
        (0..size).map(|_| Fr::rand(rng)).collect()
    }
}
