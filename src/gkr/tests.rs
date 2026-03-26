use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use ark_bls12_381::Fr;
    use ark_ff::Field;
    use ark_poly::Polynomial;
    use crate::gkr::circuit::{convert_to_boolean_mapping, evaluate_circuit, Gate, Gatetype, Layer};
    use crate::gkr::variate_polynomial::{compute_MLE};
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


    // ************ VARIATE POLY TESTS  ************
    #[test]
    fn test_create_mle_two_vars() {

        // Creates some boolean function, which just maps all possibilities to values
        // This corresponds to some layer in the circuit, mapping to the values of the gates on the next layer
        let f = |input: &[u64]| -> Fr {
            match input {
                [0,0] => Fr::from(3),
                [1,0] => Fr::from(2),
                [0,1] => Fr::from(1),
                [1,1] => Fr::from(0),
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
        let value1 = map(&[0,0]);
        let value2 = map(&[1,0]);
        let value3 = map(&[0,1]);
        let value4 = map(&[1,1]);
        println!("value1 = {:?}, value2 = {:?}", value1, value2);
        
    }

    #[test]
    fn test_add_MLE() {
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
        let output_layer: Layer = vec![
            Gate::new(Gatetype::Mult, 0, 1),
        ];

        let circuit: Circuit = vec![output_layer, middle_layer];

        // Input: [1, 2, 3, 4]
        let input: Vec<Fr> = vec![fr(1), fr(2), fr(3), fr(4)];

        let evaluated = evaluate_circuit(&circuit, input);

    }
}
