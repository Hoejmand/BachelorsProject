pub mod boolean_hypercube;
pub mod multi_to_uni;
pub mod prover;
pub mod verifier;

#[cfg(test)]
mod tests;
pub mod optimized_prover;

use ark_ff::Field;
use ark_poly::{multivariate, univariate, DenseMVPolynomial, Polynomial};
use ark_poly::univariate::SparsePolynomial;
use ark_std::iterable::Iterable;
use ark_std::rand::Rng;

use prover::Prover;
use verifier::{FinalRound, Verifier, VerifierRoundResult};
use crate::sum_check::optimized_prover::OptimizedProver;

pub trait SumCheckPoly<F: Field> {
    fn num_vars(&self) -> usize;
    fn evaluate(&self, point: &[F]) -> F;
    fn to_univariate_in_round_j(&self, j: usize, r: &[F]) -> univariate::SparsePolynomial<F>;
    fn degree_in_var(&self, var: usize) -> usize;

    fn degree_bounds(&self) -> Vec<usize> {
        (0..self.num_vars()).map(|var| self.degree_in_var(var)).collect()
    }

}

impl<F: Field> SumCheckPoly<F> for multivariate::SparsePolynomial<F, multivariate::SparseTerm> {
    fn num_vars(&self) -> usize {
        DenseMVPolynomial::num_vars(self)
    }

    fn evaluate(&self, point: &[F]) -> F {
        Polynomial::evaluate(self, &point.to_vec())
    }

    fn to_univariate_in_round_j(&self, j: usize, r: &[F]) -> SparsePolynomial<F> {
        multi_to_uni::multi_to_univariate_with_fixed_vars(self, j, r)
    }

    fn degree_in_var(&self, var: usize) -> usize {
        self.terms
            .iter()
            .map(|(_, term)| {
                term.iter()
                    .find(|(i, _)| *i == var)
                    .map(|(_, pow)| *pow)
                    .unwrap_or(0)
            })
            .max()
            .unwrap_or(0)
    }
}

pub fn run_sumcheck_rounds<F: Field, P: SumCheckPoly<F>, R: Rng>(
    mut prover: Prover<F, P>,
    mut verifier: Verifier<F>,
    rng: &mut R,
) -> Result<FinalRound<F>, ()> {
    let mut r_prev = F::zero();

    for j in 0..verifier.num_rounds() {
        let g_j = prover.round(r_prev, j);
        match verifier.round(g_j, j, rng)? {
            VerifierRoundResult::JthRound(r_j) => r_prev = r_j,
            VerifierRoundResult::FinalRound(final_round) => return Ok(final_round),
        }
    }

    Err(())
}

pub fn run_optimized_sumcheck_rounds<F: Field, P: SumCheckPoly<F>, R: Rng>(
    mut optimizedProver: OptimizedProver<F, P>,
    mut verifier: Verifier<F>,
    rng: &mut R,
) -> Result<FinalRound<F>, ()> {
    let mut r_prev = F::zero();

    for j in 0..verifier.num_rounds() {
        println!("Start of round{}", j);
        let g_j = optimizedProver.round(r_prev, j);
        /*match verifier.round(g_j, j, rng)? {
            VerifierRoundResult::JthRound(r_j) => r_prev = r_j,
            VerifierRoundResult::FinalRound(final_round) => return Ok(final_round),
        }*/
        match verifier.round(g_j, j, rng)? {
            VerifierRoundResult::JthRound(r_j) => {
                println!("JthRound is {}",j);
                r_prev = r_j;
            }
            VerifierRoundResult::FinalRound(final_round) => {
                println!("FinalRound is {}",j);
                return Ok(final_round);
            }
        }
    }

    Err(())
}

/// ORIGINAL SUM-CHECK with ORACLE ACCESS:
///
/// Function to execute the protocol interaction for a plain multivariate sparse
/// polynomial where the verifier has direct oracle access to `g`.
pub fn run_sumcheck_protocol<F: Field, R: Rng>(
    g: multivariate::SparsePolynomial<F, multivariate::SparseTerm>,
    num_vars: usize,
    rng: &mut R,
) {
    assert_eq!(DenseMVPolynomial::num_vars(&g), num_vars, "num_vars does not match the polynomial");

    let prover_poly = g.clone();
    let prover = Prover::new(prover_poly);
    let c_1 = prover.c_1();
    let verifier = Verifier::new(num_vars, c_1, g.degree_bounds());

    let final_round = run_sumcheck_rounds(prover, verifier, rng)
        .expect("Verifier rejected the proof during round");

    assert_eq!(
        final_round.expected_evaluation,
        SumCheckPoly::evaluate(&g, &final_round.random_point),
        "Final check failed: Prover's claim is invalid!"
    );
}

pub fn run_optimized_sumcheck_protocol<F: Field, R: Rng>(
    p: multivariate::SparsePolynomial<F, multivariate::SparseTerm>,
    q: multivariate::SparsePolynomial<F, multivariate::SparseTerm>,
    num_vars: usize,
    rng: &mut R,
) {
    assert_eq!(DenseMVPolynomial::num_vars(&p), num_vars, "num_vars does not match the polynomial");
    assert_eq!(DenseMVPolynomial::num_vars(&p), DenseMVPolynomial::num_vars(&q));

    let prover_poly_p = p.clone();
    let prover_poly_q = q.clone();
    let deg_p = prover_poly_p.degree_bounds();
    let deg_q = prover_poly_q.degree_bounds();

    // elementwise sum → degree of product
    let deg_g: Vec<usize> = deg_p
        .iter()
        .zip(deg_q.iter())
        .map(|(a, b)| a + b)
        .collect();

    let optimizedProver = OptimizedProver::new(prover_poly_p,prover_poly_q);
    let c_1 = optimizedProver.c_1();
    let verifier = Verifier::new(num_vars, c_1, deg_g);


    let final_round = run_optimized_sumcheck_rounds(optimizedProver, verifier, rng)
        .expect("Verifier rejected the proof during round");

    // Computes p_val and q_val individually, and multiplies to get the correct value
    let p_val = SumCheckPoly::evaluate(&p, &final_round.random_point);
    let q_val = SumCheckPoly::evaluate(&q, &final_round.random_point);

    assert_eq!(
        final_round.expected_evaluation,
        p_val * q_val,
        "Final check failed: Prover's claim is invalid!"
    );
    
    
}

