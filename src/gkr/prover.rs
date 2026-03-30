use ark_ff::Field;
use ark_poly::{DenseMultilinearExtension, Polynomial, univariate};
use ark_std::fmt::Debug;

use crate::gkr::circuit::{Circuit, EvaluatedCircuit, add_i_MLE, evaluate_circuit, mult_i_MLE};
use crate::sum_check::{SumCheckPoly, prover::Prover as SumCheckProver};
use crate::sum_check::verifier::FinalRound;
use crate::sum_check::boolean_hypercube::BooleanHypercube;

/// GKR Prover
///
/// Contains the [`circuit`], the input vector [`input`],
/// and an evaluated circuit [`evaluate_circuit`]
pub struct Prover<F: Field + Debug> {
    pub circuit: Circuit,
    pub evaluated_circuit: EvaluatedCircuit<F>,
    pub input: Vec<F>,
}

/// Wrapper around the generic [`SumCheckProver`] for one GKR layer
///
/// In each layer we need a [`SumCheckProver`], so we can utilize the sum-check implementation
/// The Layer-Prover also knows the extension of W{i+1} ([`w_i_plus_1`])
/// and the given input length k_i+1 for layer below ([`k_i_plus_1`]).
pub struct LayerSumcheckProver<F: Field + Debug> {
    sumcheck_prover: SumCheckProver<F, LayerPoly<F>>,
    w_i_plus_1: DenseMultilinearExtension<F>,
    k_i_plus_1: usize,
}

/// Stores the final claims from one GKR layer
///
/// Used for: keeping the two final sumcheck points [`b_star`] and [`c_star`], together
/// with the claimed values `w_b = W_{i+1}(b_star)` and `w_c = W_{i+1}(c_star)`.
pub struct LayerClaims<F: Field> {
    pub b_star: Vec<F>,
    pub c_star: Vec<F>,
    pub w_b: F,
    pub w_c: F,
}

impl<F: Field + Debug> Prover<F> {
    pub fn new(circuit: Circuit, input: Vec<F>) -> Self {
        let evaluated_circuit = evaluate_circuit(&circuit, input.clone());
        Self {
            circuit,
            evaluated_circuit,
            input,
        }
    }

    /// Build the GKR layer polynomial and hand it to the sumcheck prover
    ///
    /// Used for: building the layer polynomial for layer [`i`] and wrapping it in a
    /// [`LayerSumcheckProver`], so the sumcheck protocol can be run on that layer

    pub fn prove_layer(&self, i: usize, r_i: Vec<F>) -> LayerSumcheckProver<F> {
        let next_layer_vals = if i + 1 < self.evaluated_circuit.len() {
            &self.evaluated_circuit[i + 1]
        } else {
            &self.input
        };

        let k_i_plus_1 = next_layer_vals.len().next_power_of_two().ilog2() as usize;
        let mut padded_vals = next_layer_vals.clone();
        padded_vals.resize(1usize << k_i_plus_1, F::zero());
        let w_i_plus_1 =
            DenseMultilinearExtension::from_evaluations_vec(k_i_plus_1, padded_vals);

        let layer_poly = LayerPoly {
            r_i,
            add_i: add_i_MLE(&self.circuit, i, self.input.len()),
            mult_i: mult_i_MLE(&self.circuit, i, self.input.len()),
            w_i_plus_1: w_i_plus_1.clone(),
            k_i_plus_1,
        };

        LayerSumcheckProver {
            sumcheck_prover: SumCheckProver::new(layer_poly),
            w_i_plus_1,
            k_i_plus_1,
        }
    }
}

impl<F: Field + Debug> LayerSumcheckProver<F> {
    pub fn claimed_sum(&self) -> F {
        self.sumcheck_prover.c_1()
    }

    pub fn num_rounds(&self) -> usize {
        self.k_i_plus_1 * 2
    }

    /// Used for: giving the verifier the degree bound for each sumcheck round.
    pub fn degree_bounds(&self) -> Vec<usize> {
        vec![2; self.num_rounds()]
    }

    pub fn round(&mut self, r_prev: F, j: usize) -> univariate::SparsePolynomial<F> {
        self.sumcheck_prover.round(r_prev, j)
    }

    /// Used for:
    /// turning the final sumcheck point into the GKR claims [`b_star`], [`c_star`],
    /// [`w_b`], and [`w_c`].
    pub fn finalize(&self, final_round: &FinalRound<F>) -> LayerClaims<F> {
        let b_star = final_round.random_point[..self.k_i_plus_1].to_vec();
        let c_star = final_round.random_point[self.k_i_plus_1..].to_vec();
        let w_b = self.w_i_plus_1.evaluate(&b_star);
        let w_c = self.w_i_plus_1.evaluate(&c_star);

        LayerClaims {
            b_star,
            c_star,
            w_b,
            w_c,
        }
    }
}

#[derive(Clone)]
pub struct LayerPoly<F: Field + Debug> {
    pub r_i: Vec<F>,
    pub add_i: DenseMultilinearExtension<F>,
    pub mult_i: DenseMultilinearExtension<F>,
    pub w_i_plus_1: DenseMultilinearExtension<F>,
    pub k_i_plus_1: usize,
}

impl<F: Field + Debug> SumCheckPoly<F> for LayerPoly<F> {
    fn num_vars(&self) -> usize {
        self.k_i_plus_1 * 2
    }

    fn evaluate(&self, bc: &[F]) -> F {
        let b = &bc[0..self.k_i_plus_1];
        let c = &bc[self.k_i_plus_1..];

        let mut r_b_c = self.r_i.clone();
        r_b_c.extend_from_slice(b);
        r_b_c.extend_from_slice(c);

        let add_i_val = self.add_i.evaluate(&r_b_c);
        let mult_i_val = self.mult_i.evaluate(&r_b_c);
        let w_i_plus_1_b = self.w_i_plus_1.evaluate(&b.to_vec());
        let w_i_plus_1_c = self.w_i_plus_1.evaluate(&c.to_vec());

        (add_i_val * (w_i_plus_1_b + w_i_plus_1_c))
            + (mult_i_val * (w_i_plus_1_b * w_i_plus_1_c))
    }

    /// Similar to the multi_to_uni function.
    ///
    /// Difference is that in GKR we know the round polynomial can have degree 2,
    /// so evaluating only at 0 and 1 is not enough. Instead we evaluate at
    /// `t = 0, 1, 2`, sum over all remaining boolean assignments, and then
    /// interpolate (using the helper [`interpolate_deg2`]) the unique degree-2
    /// polynomial from those three values.
    fn to_univariate_in_round_j(&self, j: usize, r: &[F]) -> univariate::SparsePolynomial<F> {
        let num_free = self.num_vars() - j - 1;
        let mut evals = [F::zero(), F::zero(), F::zero()];

        for x_point in BooleanHypercube::<F>::new(num_free as u32) {
            for (t_idx, t_val) in [F::zero(), F::one(), F::from(2u64)].into_iter().enumerate() {
                let mut point = r.to_vec();
                point.push(t_val);
                point.extend(x_point.iter().copied());
                evals[t_idx] += self.evaluate(&point);
            }
        }

        interpolate_deg2(evals)
    }

    /// Returns the degree bound for one variable in the GKR layer polynomial.
    /// This is always 2
    /// Why:
    /// `add_i` and `mult_i` are multilinear, so each variable has degree at most `1`
    /// `W(b)` and `W(c)` are also multilinear
    ///
    /// In the products
    ///   `add_i(r_i,b,c) * (W(b) + W(c))`
    /// and
    ///   `mult_i(r_i,b,c) * W(b) * W(c)`,
    /// a single variable can therefore appear with degree at most `2`.
    /// So every round polynomial in this GKR sumcheck has degree at most `2`.
    /// Used in sum_check/mod.rs for degree bounds
    fn degree_in_var(&self, _var: usize) -> usize {
        2
    }
}

/// Interpolates a degree-2 polynomial from its values at `t = 0, 1, 2`.
///
/// Used for: rebuilding the univariate round polynomial in GKR sumcheck, since each
/// round polynomial has degree at most 2.
///
/// The input is [`evals`]:
/// - `evals[0] = g(0)`
/// - `evals[1] = g(1)`
/// - `evals[2] = g(2)`
fn interpolate_deg2<F: Field>(evals: [F; 3]) -> univariate::SparsePolynomial<F> {
    let two_inv = F::from(2u64).inverse().unwrap();

    // We want a polynomial g(t) = c0 + c1*t + c2*t^2.
    // Since we know g(0), g(1), and g(2), we can solve for c0, c1, and c2.
    // These formulas come from Lagrange interpolation.
    let c0 = evals[0];
    let c1 = F::from(3u64).neg() * evals[0] * two_inv
        + F::from(2u64) * evals[1]
        - evals[2] * two_inv;
    let c2 = evals[0] * two_inv - evals[1] + evals[2] * two_inv;

    univariate::SparsePolynomial::from_coefficients_vec(vec![(0, c0), (1, c1), (2, c2)])
}
