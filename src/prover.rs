
use ark_ff::Field;
use ark_poly::{multivariate, univariate};
use crate::sum_check::multi_to_univariate_with_fixed_vars;

pub struct Prover<F: Field> {
    g: multivariate::SparsePolynomial<F, multivariate::SparseTerm>,
    c_1: F,
    r: Vec<F>,
    num_vars: usize,
}

impl<F: Field> Prover<F> {
    /// Create a new [`Prover`] state with the polynomial $g$.
    pub fn new(g: multivariate::SparsePolynomial<F, multivariate::SparseTerm>) -> Self {
        let c_1 = todo!();
        let num_vars = todo!();
        Self {
            g,
            c_1,
            num_vars,
            r: Vec::with_capacity(num_vars),
        }
    }

    /// Get the value $C_1$ that prover claims equal true answer.
    pub fn c_1(&self) -> F {
        self.c_1
    }


    pub fn round(&mut self, r_prev: F, j: usize) -> univariate::SparsePolynomial<F> {
        if j != 0 {
            self.r.push(r_prev);
        }
        multi_to_univariate_with_fixed_vars(&self.g, j, &self.r)
    }
}

