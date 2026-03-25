use ark_ff::Zero;
use ark_poly::multivariate;
use ark_std::rand::Rng;
use ark_test_curves::bls12_381::Fr;
use crate::prover::Prover;
use crate::verifier::{Verifier, VerifierRoundResult};

mod boolean_hypercube;
mod multi_to_uni;
mod prover;
mod verifier;
#[cfg(test)]
mod tests;
fn main() {
    println!("Hello, world!");
}


/// Function to execute the protocol interaction
pub fn run_sumcheck_protocol<R: Rng>(
    g: multivariate::SparsePolynomial<Fr, multivariate::SparseTerm>,
    num_vars: usize,
    rng: &mut R
) {
    // Setup
    let mut prover = Prover::new(g.clone());
    let c_1 = prover.c_1();
    let mut verifier = Verifier::new(num_vars, c_1, g);

    // Protocol Execution
    let mut r_prev = Fr::zero();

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