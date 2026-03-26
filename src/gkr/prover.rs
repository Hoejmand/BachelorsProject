use ark_ff::Field;
use ark_poly::DenseMultilinearExtension;
use crate::gkr::circuit::{evaluate_circuit, Gate, Gatetype, Layer, EvaluatedCircuit, Circuit};
use crate::sum_check::{prover::Prover as SumCheckProver, verifier::{Verifier as SumCheckVerifier, VerifierRoundResult}, SumCheckPoly};


pub struct Prover<F:Field> {
    circuit: Circuit,
    evaluated_circuit: EvaluatedCircuit<F>,
    input: Vec<F>,
}

impl <F:Field> Prover<F> {
    pub fn new(circuit: Circuit, input: Vec<F>) -> Self {
        let eval_c = evaluate_circuit(&circuit, input.clone());
        Self {
            circuit,
            evaluated_circuit: eval_c.clone(),
            input: input.clone(),
        }
    }

    pub fn prove_layer(&mut self, r_i: Vec<F>) {
        // 1. Get MLE of W_{i+1} from self.evaluated_circuit
        // 2. Construct the virtual polynomial f_{r_i}(b, c) using r_i, W_{i+1}, add_i, mult_i
        // 3. Initialize SumCheckProver with this virtual polynomial
        // 4. Run the sum_check rounds and return the proof and the claims (v_b, v_c)

        todo!()
    }
}


pub struct LayerPoly<F:Field> {
    pub r_i: F,
    pub add_i: DenseMultilinearExtension<F>,
    pub mult_i: DenseMultilinearExtension<F>,
    pub w_i_plus_1: DenseMultilinearExtension<F>,
    pub k_i_plus_1: usize, // size of variable b and c
}