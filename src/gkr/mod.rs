use crate::gkr::circuit::Circuit;
use crate::gkr::optimized_prover::OptimizedProver as OptimizedGkrProver;
use crate::gkr::prover::{LayerSumcheckProver, Prover};
use crate::gkr::verifier::{LayerVerification, Verifier};
use ark_ff::Field;
use ark_poly::{univariate, DenseMultilinearExtension, Polynomial};
use ark_std::fmt::Debug;
use rand::Rng;

pub mod circuit;
pub mod optimized_prover;
pub mod prover;
pub mod variate_polynomial;
pub mod verifier;
pub mod custom_circuit;

#[cfg(test)]
mod tests;

pub fn run_gkr_protocol<F: Field + Debug, R: Rng>(
    circuit: Circuit,
    input: Vec<F>,
    rng: &mut R,
) -> Result<(), Box<dyn std::error::Error>> {
    let gkr_prover: Prover<F> = Prover::new(circuit.clone(), input.clone());
    let mut gkr_verifier: Verifier<F> = Verifier::new(circuit.clone(), input.len());

    // Prover sends D
    // Verifier picks r_0
    // The remainder of the protocol is devoted to confirming that
    // ----> m_0 = W_0(r_0)
    // (It's the MLE of W_0! - but I can't make tilde sign)*

    let mut m_i: F = *gkr_prover
        .evaluated_circuit
        .first()
        .and_then(|layer| layer.first())
        .ok_or("Circuit must contain at least one output gate")?;
    let mut r_i: Vec<F> = Vec::new();

    // For loop from i in [0, 1, ..., d-1]
    // In each round define the 2k_i+1 variante polynomial
    // and sumcheck the claim sum is equal to m_i
    // Do the line trick, so we don't expand the forward check to double for each round
    for i in 0..circuit.len() {
        let mut layer_prover: LayerSumcheckProver<F> = gkr_prover.prove_layer(i, r_i.clone());
        if layer_prover.claimed_sum() != m_i {
            return Err(format!("Layer {i}: bad sum claim").into());
        }

        let layer_check: LayerVerification<F> = gkr_verifier
            .verify_layer(i, m_i, &r_i, &mut layer_prover, rng)
            .map_err(|_| format!("Layer {i}: sumcheck verification failed"))?;
        let q_i: univariate::SparsePolynomial<F> =
            layer_prover.build_q(&layer_check.b_star, &layer_check.c_star);
        let _ = gkr_verifier
            .line_trick(
                q_i,
                layer_check.b_star,
                layer_check.c_star,
                layer_check.w_b,
                layer_check.w_c,
                rng,
            )
            .map_err(|_| format!("Layer {i}: line check failed"))?;

        m_i = gkr_verifier
            .m
            .last()
            .copied()
            .ok_or_else(|| format!("Layer {i}: missing updated claim after line check"))?;
        r_i = gkr_verifier
            .r
            .last()
            .cloned()
            .ok_or_else(|| format!("Layer {i}: missing updated randomness after line check"))?;
    }

    // Verifier checks directly m_d = W_d(r_d)
    // W_d is simply the MLE of the input
    let input_mle = build_input_mle(&input);

    if input_mle.evaluate(&r_i) != m_i {
        return Err("Final input check failed".into());
    }

    Ok(())
}

/// Make an extension of the input vector
/// Used for the last check
fn build_input_mle<F: Field>(input: &[F]) -> DenseMultilinearExtension<F> {
    assert!(
        !input.is_empty(),
        "Input layer must contain at least one value"
    );

    let num_vars = if input.len() == 1 {
        0
    } else {
        input.len().next_power_of_two().ilog2() as usize
    };
    let mut padded_input = input.to_vec();
    padded_input.resize(1usize << num_vars, F::zero());

    DenseMultilinearExtension::from_evaluations_vec(num_vars, padded_input)
}

/// Optimized GKR function
/// Uses the implementation of ['optimized_prover']
pub fn run_optimized_gkr_protocol<F: Field + Debug, R: Rng>(
    circuit: Circuit,
    input: Vec<F>,
    rng: &mut R,
) -> Result<(), Box<dyn std::error::Error>> {
    let gkr_prover = OptimizedGkrProver::new(circuit.clone(), input.clone());
    let mut gkr_verifier: Verifier<F> = Verifier::new(circuit.clone(), input.len());

    let mut m_i: F = *gkr_prover
        .evaluated_circuit
        .first()
        .and_then(|layer| layer.first())
        .ok_or("Circuit must contain at least one output gate")?;
    let mut r_i: Vec<F> = Vec::new();

    for i in 0..circuit.len() {
        let mut layer_prover = gkr_prover.prove_layer(i, r_i.clone());
        if layer_prover.claimed_sum() != m_i {
            return Err(format!("Layer {i}: bad sum claim").into());
        }

        let layer_check: LayerVerification<F> = gkr_verifier
            .verify_layer(i, m_i, &r_i, &mut layer_prover, rng)
            .map_err(|_| format!("Layer {i}: sumcheck verification failed"))?;
        let q_i: univariate::SparsePolynomial<F> =
            layer_prover.build_q(&layer_check.b_star, &layer_check.c_star);
        gkr_verifier
            .line_trick(
                q_i,
                layer_check.b_star,
                layer_check.c_star,
                layer_check.w_b,
                layer_check.w_c,
                rng,
            )
            .map_err(|_| format!("Layer {i}: line check failed"))?;

        m_i = gkr_verifier
            .m
            .last()
            .copied()
            .ok_or_else(|| format!("Layer {i}: missing updated claim after line check"))?;
        r_i = gkr_verifier
            .r
            .last()
            .cloned()
            .ok_or_else(|| format!("Layer {i}: missing updated randomness after line check"))?;
    }

    let input_mle = build_input_mle(&input);
    if input_mle.evaluate(&r_i) != m_i {
        return Err("Final input check failed".into());
    }

    Ok(())
}
