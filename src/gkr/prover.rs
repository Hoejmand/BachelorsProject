use ark_ff::Field;
use ark_std::fmt::Debug;
use ark_poly::{DenseMultilinearExtension, Polynomial};
use ark_std::iterable::Iterable;
use crate::gkr::circuit::{add_i_MLE, evaluate_circuit, mult_i_MLE, Circuit, EvaluatedCircuit};
use crate::sum_check::SumCheckPoly;

pub struct Prover<F: Field + Debug> {
    pub circuit: Circuit,
    pub evaluated_circuit: EvaluatedCircuit<F>,
    pub input: Vec<F>,
}

impl<F: Field + Debug> Prover<F> {
    pub fn new(circuit: Circuit, input: Vec<F>) -> Self {
        let eval_c = evaluate_circuit(&circuit, input.clone());
        Self {
            circuit,
            evaluated_circuit: eval_c,
            input,
        }
    }

    pub fn prove_layer(&mut self, i: usize, r_i: Vec<F>) {
        // Get MLE of W_{i+1} from self.evaluated_circuit
        let next_layer_vals = if (i < self.evaluated_circuit.len()) {
            &self.evaluated_circuit[i + 1];
        } else { 
            &self.input;
        };
        let k = (next_layer_vals.len() as f64).log2().ceil() as usize;
        let w_i_plus_1 = DenseMultilinearExtension::from_evaluations_vec(k, next_layer_vals.clone());

        // Construct the virtual polynomial f_{r_i}(b, c) using r_i, W_{i+1}, add_i, mult_i
        let add_i  = add_i_MLE(&self.circuit, i, self.input.len());
        let mult_i = mult_i_MLE(&self.circuit, i, self.input.len());

        // Initialize SumCheckProver with this virtual polynomial
        let poly = LayerPoly { r_i: &r_i, add_i: &add_i, mult_i: &mult_i, w_i_plus_1: &w_i_plus_1, k_i_plus_1: k };

        // Run the sum_check rounds and return the proof and the claims (v_b, v_c)
        todo!("wire into our sumcheck prover")
    }
}

pub struct LayerPoly<'a, F: Field + Debug> {
    pub r_i: &'a [F],
    pub add_i: &'a DenseMultilinearExtension<F>,
    pub mult_i: &'a DenseMultilinearExtension<F>,
    pub w_i_plus_1: &'a DenseMultilinearExtension<F>,
    pub k_i_plus_1: usize,
}

impl<'a, F: Field + Debug> SumCheckPoly<F> for LayerPoly<'a, F> {
    fn num_vars(&self) -> usize {
        self.k_i_plus_1 * 2
    }

    fn evaluate(&self, bc: &[F]) -> F {
        let b = &bc[0..self.k_i_plus_1];
        let c = &bc[self.k_i_plus_1..];

        let mut r_b_c = self.r_i.to_vec();
        r_b_c.extend_from_slice(b);
        r_b_c.extend_from_slice(c);


        let add_i_val = self.add_i.evaluate(&r_b_c);
        let mult_i_val = self.mult_i.evaluate(&r_b_c);

        let w_i_plus_1_b = self.w_i_plus_1.evaluate(&b.to_vec());
        let w_i_plus_1_c = self.w_i_plus_1.evaluate(&c.to_vec());

        (add_i_val * (w_i_plus_1_b + w_i_plus_1_c)) + (mult_i_val * (w_i_plus_1_b * w_i_plus_1_c))
    }

    fn to_univariate_in_round_j(&self, j: usize, r: &[F]) -> ark_poly::univariate::SparsePolynomial<F> {
        todo!()
    }
}



