use ark_ff::Field;
use ark_poly::Polynomial;
use rand::Rng;
use crate::gkr::circuit::{convert_to_boolean_mapping, evaluate_circuit, Circuit};
use crate::gkr::prover::{LayerSumcheckProver, Prover};
use crate::gkr::variate_polynomial::compute_MLE;
use crate::gkr::verifier::{LayerVerification, Verifier};

pub mod circuit;
pub mod verifier;
pub mod prover;
pub mod variate_polynomial;

#[cfg(test)]
mod tests;

/*
pub fn run_gkr_protocol<F: Field, R: Rng> (circuit: Circuit, input: Vec<F>, rng: &mut R) -> Result<(), Box<dyn std::error::Error>>  {
    let mut gkr_prover: Prover<F> = Prover::new(circuit.clone(), input.clone());
    let mut gkr_verifier: Verifier<F> = Verifier::new(circuit.clone(), input.len());

    // Prover sends D
    // Verifier picks r_0
    // The remainder of the protocol is devoted to confirming that
    // ----> m_0 = W_0(r_0)
    // (It's the MLE of W_0! - but I can't make tilde sign)*

    let mut m_i: F = gkr_prover.evaluated_circuit[0][0];
    let mut r_i: Vec<F> = Vec::new();


    // For loop from i in [0, 1, ..., d-1]
    // In each round define the 2k_i+1 variante polynomial
    // and sumcheck the claim sum is equal to m_i
    // Do the line trick, so we don't expand the forward check to double for each round
    for i in 0..circuit.len() {
        let mut layer_prover : LayerSumcheckProver<F> = gkr_prover.prove_layer(i, r_i.clone());
        if layer_prover.claimed_sum() != m_i {
            return Err(format!("layer {i}: bad sum claim").into());
        }

        let layer_check: LayerVerification<F> = gkr_verifier.verify_layer(i, m_i, &r_i, &mut layer_prover, rng)?;
        let q_i = layer_check.something();
        let _ = gkr_verifier.line_trick(q_i, layer_check.b_star, layer_check.c_star, layer_check.w_b, layer_check.w_c, rng);

        m_i = q_i.evaluate(layer_check.final_round.random_point);
        r_i = gkr_verifier.r[i].clone();
    }

    // Verifier checks directly m_d = W_d(r_d)
    // W_d is simply the MLE of the input
    let input_mle = compute_MLE(convert_to_boolean_mapping(input.clone()), input.len());

    if input_mle.evaluate(&r_i) != m_i {
        return Err("final input check failed".into());
    }

    todo!()

}

*/