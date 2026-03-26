use crate::sum_check::boolean_hypercube::BooleanHypercube;
use ark_ff::{Field, Zero};
use ark_poly::multivariate::Term;
use ark_poly::{univariate, DenseMVPolynomial};
use univariate::SparsePolynomial;



/// Turn a multivariate polynomial into a univariate polynomial
///
/// poly: Multivariate-Polynomium we want to make Univariate
/// j: index
/// at: a 'read-only'-slice of the previous determined coordinates by the sum in ['multi_to_univariate_with_fixed_vars']
///
fn multi_to_univariate_at_xj<F: Field, P: DenseMVPolynomial<F>>(
    poly: &P,
    j: usize,
    at: &[F],
) -> SparsePolynomial<F> {
    // Create an all zero reuslt and save the location for 'at'
    let mut result = SparsePolynomial::zero();
    let mut temp_at = at.to_vec();
    temp_at[j] = F::one();

    // Loop over each coeff in the polynomial
    for (coeff, term) in poly.terms() {
        let eval = term.evaluate(&temp_at);
        let power = match term.vars().iter().zip(term.powers().iter()).find(|&(&v, _)| v == j) {
            Some((_, p)) => *p,
            None => 0,
        };

        let new_coeff = *coeff * eval;
        result += &SparsePolynomial::from_coefficients_slice(&[(power, new_coeff)]);
    }
    result
}




/// Computing Prover's j-th round univariate polynomials
///
/// Each round Prover has to send Verifier a univariate polynomial that is claimed to be
///   --> sum g(r_1, r_2, ... r_{j-1}, X_j, ..., {X_n})
///
pub fn multi_to_univariate_with_fixed_vars<F: Field, P: DenseMVPolynomial<F>>(
    g: &P,
    j: usize,
    r: &[F],
) -> SparsePolynomial<F> {
    let mut result = SparsePolynomial::<F>::zero();

    // A Boolean hypercube over variables X_{j+1}...X_{n}.
    for x_point in BooleanHypercube::<F>::new((g.num_vars() - j - 1) as u32) {
        // Create a vector of the parameters to g
        // [r_1,...,r_{j-1},1,X_{j+1},...,X_n]
        let mut point = r.to_vec();
        point.push(F::one());
        point.extend(x_point.into_iter());

        let intermediate_res = multi_to_univariate_at_xj(g, j, &point);
        result += &intermediate_res;
    }

    result
}

