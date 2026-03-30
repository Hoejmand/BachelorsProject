use ark_ff::Field;
use ark_poly::{univariate, Polynomial};
use ark_std::rand::Rng;

/// State for the reusable sumcheck verifier.
///
/// This verifier only checks the round-to-round consistency constraints and
/// records the final random point/value. The caller is responsible for the
/// protocol-specific final oracle check.
pub struct Verifier<F: Field> {
    n: usize,
    c_1: F,
    g_prev: Option<univariate::SparsePolynomial<F>>,
    r: Vec<F>,
    degree_bounds: Vec<usize>,
}

/// Information produced by the verifier in the last round of the sumcheck protocol.
///
/// This struct stores:
/// [`random_point`]: the full vector `r` chosen across all rounds.
/// [`expected_evaluation`]: the value the prover is now committed to at that point, namely `g(r)`.
///
/// This is useful because the sumcheck protocol ends by reducing the original
/// sum claim to a single claim about the polynomial (evaluated at one random point). 
/// The caller can then perform the final protocol-specific check.
pub struct FinalRound<F: Field> {
    pub random_point: Vec<F>,
    pub expected_evaluation: F,
}

/// Result returned by the verifier after processing one prover message.
///
/// [`JthRound(F)`]: the protocol should continue, and the field
/// element is the verifier's new random challenge for the next round.
/// 
/// [`FinalRound(FinalRound<F>)`]: the sumcheck rounds are complete, and the
/// verifier now "reveals" the final random point together with the claimed
/// evaluation at that point.
pub enum VerifierRoundResult<F: Field> {
    JthRound(F),
    FinalRound(FinalRound<F>),
}

impl<F: Field> Verifier<F> {
    /// Create the new state of the [`Verifier`].
    ///
    /// `n` is the number of variables in the sumcheck polynomial and
    /// `degree_bounds[j]` is the degree bound for the `j`th round polynomial.
    pub fn new(n: usize, c_1: F, degree_bounds: Vec<usize>) -> Self {
        // Degree check first
        assert_eq!(degree_bounds.len(), n, "degree bounds must match num vars");
        
        Self {
            n,
            c_1,
            g_prev: None,
            r: Vec::with_capacity(n),
            degree_bounds,
        }
    }

    /// Receive and evaluate a prover message for round `j`.
    pub fn round<R: Rng>(
        &mut self,
        g_j: univariate::SparsePolynomial<F>,
        j: usize,
        rng: &mut R,
    ) -> Result<VerifierRoundResult<F>, ()> {
        
        // Check if j is out of bounds
        if j >= self.n { return Err(()); }
        // Check g_j is within the degree bound
        if g_j.degree() > self.degree_bounds[j] { return Err(()); }
        
        let expected_sum = if j == 0 {
            self.c_1
        } else {
            let g_prev = self.g_prev.as_ref().ok_or(())?;
            let r_prev = self.r.last().ok_or(())?;
            g_prev.evaluate(r_prev)
        };

        if expected_sum != g_j.evaluate(&F::zero()) + g_j.evaluate(&F::one()) {
            return Err(());
        }

        let r_j = F::rand(rng);
        let expected_evaluation = g_j.evaluate(&r_j);

        self.g_prev = Some(g_j);
        self.r.push(r_j);

        if j + 1 == self.n {
            // Reached final round
            Ok(VerifierRoundResult::FinalRound(FinalRound {
                random_point: self.r.clone(),
                expected_evaluation,
            }))
        } else {
            // Reached j'th round
            Ok(VerifierRoundResult::JthRound(r_j))
        }
    }

    pub fn num_rounds(&self) -> usize {
        self.n
    }

    pub fn num_rounds_consumed(&self) -> usize {
        self.r.len()
    }
}