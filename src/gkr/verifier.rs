use ark_ff::Field;
use ark_poly::{univariate, DenseMultilinearExtension, Polynomial};
use ark_std::fmt::Debug;
use ark_std::rand::Rng;

use crate::gkr::circuit::{add_i_MLE, mult_i_MLE, Circuit};
use crate::gkr::prover::GkrLayerProver;
use crate::sum_check::verifier::{FinalRound, Verifier as SumCheckVerifier, VerifierRoundResult};

/// GKR Verifier
///
/// Contains the `circuit`, the size of the input `input_len`,
/// a vector of each rounds claim `m` and a vec of the challenges `r`
pub struct Verifier<F: Field> {
    pub circuit: Circuit,
    pub input_len: usize,
    pub m: Vec<F>,
    pub r: Vec<Vec<F>>,
}

/// A struct containing information neccesary for verifying the layer
///
/// Used for: saving the result of the layer sumcheck, so we can do the final GKR check
/// and continue with the line trick.
///
/// Contains the `final_round`, challenge `b_star`and `c_star`
/// and values `w_b` and `w_c`. They are:
/// `w_b = W_{i+1}(b*)` and `w_c = W_{i+1}(c*)`
pub struct LayerVerification<F: Field> {
    pub final_round: FinalRound<F>,
    pub b_star: Vec<F>,
    pub c_star: Vec<F>,
    pub w_b: F,
    pub w_c: F,
}

impl<F: Field + Debug> Verifier<F> {
    pub fn new(circuit: Circuit, input_len: usize) -> Self {
        Self {
            circuit,
            input_len,
            m: vec![],
            r: vec![],
        }
    }

    /// Verify the sumcheck instance for one GKR layer. The caller provides the
    /// current layer claim `m_i` and random point `r_i`.
    pub fn verify_layer<P: GkrLayerProver<F>, R: Rng>(
        &self,
        layer: usize,
        claimed_sum: F,
        r_i: &[F],
        layer_prover: &mut P,
        rng: &mut R,
    ) -> Result<LayerVerification<F>, ()> {
        let mut sumcheck_verifier = SumCheckVerifier::new(
            layer_prover.num_rounds(),
            claimed_sum,
            layer_prover.degree_bounds(),
        );

        let mut r_prev = F::zero();
        let final_round = loop {
            let j = sumcheck_verifier.num_rounds_consumed();
            let g_j = layer_prover.round(r_prev, j);
            match sumcheck_verifier.round(g_j, j, rng)? {
                VerifierRoundResult::JthRound(r_j) => r_prev = r_j,
                VerifierRoundResult::FinalRound(final_round) => break final_round,
            }
        };

        let claims = layer_prover.finalize(&final_round);
        let add_i = add_i_MLE(&self.circuit, layer, self.input_len);
        let mult_i = mult_i_MLE(&self.circuit, layer, self.input_len);

        if final_round.expected_evaluation
            != evaluate_layer_claim(
                &add_i,
                &mult_i,
                r_i,
                &claims.b_star,
                &claims.c_star,
                claims.w_b,
                claims.w_c,
            )
        {
            return Err(());
        }

        Ok(LayerVerification {
            final_round,
            b_star: claims.b_star,
            c_star: claims.c_star,
            w_b: claims.w_b,
            w_c: claims.w_c,
        })
    }

    /// The Line Trick
    /// `w_b = W_{i+1}(b*)` and `w_c = W_{i+1}(c*)`.
    pub fn line_trick<R: Rng>(
        &mut self,
        q: univariate::SparsePolynomial<F>,
        b_star: Vec<F>,
        c_star: Vec<F>,
        w_b: F,
        w_c: F,
        rng: &mut R,
    ) -> Result<(), ()> {
        if q.evaluate(&F::zero()) != w_b || q.evaluate(&F::one()) != w_c {
            return Err(());
        }

        // Degree check. Total_degree*
        let degree_bound = b_star.len();
        if q.degree() > degree_bound {
            return Err(());
        }

        let r_star = F::rand(rng);
        self.m.push(q.evaluate(&r_star));

        // Update the random point for the next layer: r_{i+1} = l(r*)
        // The line l(t) can be represented as the following:
        // l(t) = b_star + t · (c_star - b_star)
        //       => l(0) = b_star,   l(1) = c_star
        // Source: https://blog.chainsafe.io/understanding-gkr/
        let r_i_plus_1: Vec<F> = b_star
            .iter()
            .zip(c_star.iter())
            .map(|(b, c)| *b + r_star * (*c - *b))
            .collect();
        self.r.push(r_i_plus_1);

        Ok(())
    }

    /// A helper to verify the inputs
    ///
    /// FAKE-IT implementation!!
    pub fn verify_inputs(&self, _actual_inputs: &[F]) -> bool {
        true
        // TODO: will this even be needed?
    }
}

/// Evaluates the final GKR layer claim.
///
/// Used for: checking what the layer-polynomial should equal after sumcheck ends.
///
/// Here `r_i`, `b_star`, and `c_star` are combined into one point, and we compute
/// `add_i(r_i, b_star, c_star) * (w_b + w_c) + mult_i(r_i, b_star, c_star) * w_b * w_c`
///
/// `w_b` and `w_c` are the claimed values of `W_{i+1}` at `b_star` and `c_star`.
fn evaluate_layer_claim<F: Field>(
    add_i: &DenseMultilinearExtension<F>,
    mult_i: &DenseMultilinearExtension<F>,
    r_i: &[F],
    b_star: &[F],
    c_star: &[F],
    w_b: F,
    w_c: F,
) -> F {
    let mut r_b_c = r_i.to_vec();
    r_b_c.extend_from_slice(b_star);
    r_b_c.extend_from_slice(c_star);

    let add_i_val = add_i.evaluate(&r_b_c);
    let mult_i_val = mult_i.evaluate(&r_b_c);

    (add_i_val * (w_b + w_c)) + (mult_i_val * (w_b * w_c))
}
