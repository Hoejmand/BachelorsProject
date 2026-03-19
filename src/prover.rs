
use ark_ff::Field;
use ark_poly::{multivariate, univariate, DenseMVPolynomial, Polynomial};
use crate::boolean_hypercube::BooleanHypercube;
use crate::sum_check::multi_to_univariate_with_fixed_vars;
use crate::verifier::Verifier;

pub struct Prover<F: Field> {
    g: multivariate::SparsePolynomial<F, multivariate::SparseTerm>,
    c_1: F,
    r: Vec<F>,
}

impl<F: Field> Prover<F> {
    /// Create a new [`Prover`] with the polynomial g.
    pub fn new(g: multivariate::SparsePolynomial<F, multivariate::SparseTerm>) -> Self {
        let num_vars = g.num_vars();

        // Sum the polynomial over the boolean hypercube to get C_1
        let mut c_1 = F::zero();
        for point in BooleanHypercube::<F>::new(num_vars as u32) {
            c_1 += g.evaluate(&point);
        }

        Self {
            g,
            c_1,
            r: Vec::with_capacity(num_vars),
        }
    }

    /// Get the value C_1 that prover claims equal true answer.
    pub fn c_1(&self) -> F {
        self.c_1
    }

    /// Round function for the [`Prover`]
    /// 
    /// Add the previous challenge to the r vector and then 
    /// make the multivariate polynomial to a univariate with fixed vars 
    pub fn round(&mut self, r_prev: F, j: usize) -> univariate::SparsePolynomial<F> {
        if j != 0 {
            self.r.push(r_prev);
        }
        multi_to_univariate_with_fixed_vars(&self.g, j, &self.r)
    }
}

