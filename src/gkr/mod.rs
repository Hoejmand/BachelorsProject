use ark_ff::Field;
use rand::Rng;
use crate::gkr::circuit::{evaluate_circuit, Circuit};
use crate::gkr::prover::{LayerSumcheckProver, Prover};
use crate::gkr::variate_polynomial::compute_MLE;
use crate::gkr::verifier::Verifier;

pub mod circuit;
pub mod verifier;
pub mod prover;
pub mod variate_polynomial;

#[cfg(test)]
mod tests;

pub fn run_gkr_protocol<F: Field, R: Rng> (circuit: Circuit, input: Vec<F>, rng: &mut R)  {
    let mut gkr_prover: Prover<F> = prover::Prover::new(circuit, input.clone());
    let mut gkr_verifier: Verifier<F> = verifier::Verifier::new(circuit, input.len());

    // Prover sends D
    // Verifier picks r_0
    // The remainder of the protocol is devoted to confirming that
    // ----> m_0 = W_0(r_0)
    // (It's the MLE of W_0! - but can't make tilde)*

    let mut m_i = gkr_prover.evaluated_circuit[0].clone();
    let mut r_i = Vec::new();


    // For loop from i in [0, 1, ..., d-1]
    // In each round define the 2k_i+1 variante polynomial
    // and sumcheck the claim sum is equal to m_i
    // Do the line trick, so we don't expand the forward check to double for each round
    for i in 0..circuit.len() {
        let mut layer_prover : LayerSumcheckProver<F> = gkr_prover.prove_layer(i, r_i.clone());
        assert_eq!(layer_prover.claimed_sum(), m_i.iter().sum(), "The claimed sum of layer {i} doesn't match")

        let layer_check = gkr_verifier.verify_layer(i, m_i.iter().sum(), &r_i, &mut layer_prover, rng)?;
        let q = layer_check.something();
        gkr_verifier.line_trick(q, layer_check.b_star, layer_check.c_star, layer_check.w_b, layer_check.w_c)?;

        m_i = q.evaluate(r_star);
        r_i = gkr_verifier.r[i].clone();
    }

    // Verifier checks directly m_d = W_d(r_d)
    // W_d is simply the MLE of the input

    let input_mle = compute_MLE(input);
    assert_eq!(input_mle.evaluate(&r_i), m_i, "Final check didn't succeed");
    todo!()

}