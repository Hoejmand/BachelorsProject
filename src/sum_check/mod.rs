pub mod boolean_hypercube;
pub mod multi_to_uni;
pub mod prover;
pub mod verifier;

#[cfg(test)]
mod tests;

use ark_ff::{Field, Zero};
use ark_poly::{multivariate, univariate, DenseMVPolynomial, Polynomial};
use ark_poly::univariate::SparsePolynomial;
use ark_std::rand::Rng;
use ark_test_curves::bls12_381::Fr;

use prover::Prover;
use verifier::{Verifier, VerifierRoundResult};

// MADE TO BE COMPATIBLE WITH GKR PROTOCOL
pub trait SumCheckPoly<F: Field> {
    fn num_vars(&self) -> usize;
    fn evaluate(&self, point: &[F]) -> F;
    fn to_univariate_in_round_j(&self, j: usize, r: &[F]) -> univariate::SparsePolynomial<F>;
}

impl<F:Field> SumCheckPoly<F> for multivariate::SparsePolynomial<F, multivariate::SparseTerm> {
    fn num_vars(&self) -> usize {
        DenseMVPolynomial::num_vars(self)
    }
    fn evaluate(&self, point: &[F]) -> F {
        Polynomial::evaluate(self, &point.to_vec())
    }
    fn to_univariate_in_round_j(&self, j: usize, r: &[F]) -> SparsePolynomial<F> {
        multi_to_uni::multi_to_univariate_with_fixed_vars(self, j, r)
    }
}



/// Function to execute the protocol interaction
pub fn run_sumcheck_protocol<F:Field, R: Rng>(
    g: multivariate::SparsePolynomial<F, multivariate::SparseTerm>,
    num_vars: usize,
    rng: &mut R
) {
    // Setup
    let mut prover = Prover::new(g.clone());
    let c_1 = prover.c_1();
    let mut verifier = Verifier::new(num_vars, c_1, g);

    // Protocol Execution
    let mut r_prev = F::zero();

    for j in 0..num_vars {
        // Prover generates the univariate polynomial for round j
        let g_j = prover.round(r_prev, j);

        // Verifier processes g_j and replies with a random challenge
        let verifier_res = verifier.round(g_j, j, rng).expect("Verifier rejected the proof during round");

        // Either finished an iteration or finished the whole check
        match verifier_res {
            VerifierRoundResult::JthRound(r_j) => {
                r_prev = r_j; // Pass challenge to Prover for next round
            }
            VerifierRoundResult::FinalRound(is_valid) => {
                assert!(is_valid, "Final check failed: Prover's claim is invalid!");
            }
        }
    }
}


// TODO: Not done correctly, just an idea
pub fn run_sumcheck_protocol_gkr<F:Field, P: SumCheckPoly<F>, R: Rng>(
    num_vars: usize,
    mut prover: Prover<F, P>,
    mut verifier: Verifier<F>,
    rng: &mut R
) {

    // Protocol Execution
    let mut r_prev = F::zero();

    for j in 0..num_vars {
        // Prover generates the univariate polynomial for round j
        let g_j = prover.round(r_prev, j);

        // Verifier processes g_j and replies with a random challenge
        let verifier_res = verifier.round(g_j, j, rng).expect("Verifier rejected the proof during round");

        // Either finished an iteration or finished the whole check
        match verifier_res {
            VerifierRoundResult::JthRound(r_j) => {
                r_prev = r_j; // Pass challenge to Prover for next round
            }
            VerifierRoundResult::FinalRound(is_valid) => {
                assert!(is_valid, "Final check failed: Prover's claim is invalid!");
            }
        }
    }
}
