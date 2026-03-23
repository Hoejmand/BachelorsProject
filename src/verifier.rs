use ark_ff::Field;
use ark_poly::{multivariate, univariate, Polynomial};
use ark_std::rand::Rng;

/// Struct for the Verifier
/// n - degree of poly
/// C_1 - the value claimed to be true answer by the [`Prover`].
/// g - the polynimial itself for oracle access by the [`Verifier`].
///
pub struct Verifier<F: Field> {
    n: usize,
    c_1: F,
    g_prev: Option<univariate::SparsePolynomial<F>>,
    r: Vec<F>,
    g: multivariate::SparsePolynomial<F, multivariate::SparseTerm>,
}

pub enum VerifierRoundResult<F: Field> {
    JthRound(F),
    FinalRound(bool),
}

impl<F: Field> Verifier<F> {
    /// Create the new state of the [`Verifier`].
    ///
    /// n - degree of the polynomial
    /// C_1 - the value claimed to be true answer by the [`Prover`].
    /// g - the polynimial itself for oracle access by the [`Verifier`].
    pub fn new(n: usize, c_1 : F, g: multivariate::SparsePolynomial<F, multivariate::SparseTerm>) -> Self {
        Self { n, c_1, g_prev: None, r: Vec::with_capacity(n), g }
    }

    /*
    pub fn set_c_1(&mut self, c_1: F) {
        self.c_1 = c_1;
    }
    */

    /// Round function for the [`Verifier`]
    pub fn round<R: Rng>(&mut self, g_j: univariate::SparsePolynomial<F>, j: usize, rng: &mut R, ) -> Result<VerifierRoundResult<F>, ()> {
        // Create the challenge
        let r_j = F::rand(rng);

        // Check: g_j of degree most deg_j(g)
        if !check_degree(self.g.clone(), g_j.clone(), j) { return Err(()) }

        if self.r.is_empty() {
            // First Round
            // Verifier checks: C_1 == g_j (0) + g_j (1)
            if self.c_1 != g_j.evaluate(&F::zero()) + g_j.evaluate(&F::one()) {
                Err(())
            } else {
                self.g_prev = Some(g_j);
                self.r.push(r_j);

                Ok(VerifierRoundResult::JthRound(r_j))
            }

        } else if self.r.len() == (self.n - 1) {
            // Last round
            self.r.push(r_j);
            Ok(VerifierRoundResult::FinalRound(g_j.evaluate(&r_j) == self.g.evaluate(&self.r)))

        } else {
            // j-th round
            let g_jprev = &self.g_prev;
            let r_jprev = self.r.last().unwrap();

            // Verifier checks: g_{j-1} (r_{j-1}) == g_j (0) + g_j (1)
            if g_jprev.clone().expect("Option(g.prev) was None in j'th round").evaluate(r_jprev) != (g_j.evaluate(&F::zero()) + g_j.evaluate(&F::one())) {
                return Err(());
            }

            self.g_prev = Some(g_j);
            self.r.push(r_j);

            Ok(VerifierRoundResult::JthRound(r_j))
        }
    }
}

fn check_degree<F: Field> (g: multivariate::SparsePolynomial<F, multivariate::SparseTerm>, g_j: univariate::SparsePolynomial<F>, j:usize) -> bool {
    let deg_g_j = g_j.degree();

    // SPARSEPOLY: [(COEFF ,(INDEX, POWER)), ..., (COEFF ,(INDEX, POWER))]
    // (INDEX, POWER) is called a ´term´
    let deg_j_of_g = g.terms
        .iter()
        .map(|(_, term)| {
            // Find exponent of x_j in this term
            term.iter()
                .find(|(i, _)| *i == j)
                .map(|(_, pow)| *pow)
                .unwrap_or(0)
        })
        .max()
        .unwrap_or(0);

    return deg_g_j <= deg_j_of_g
}