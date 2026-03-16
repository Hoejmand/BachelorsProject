use std::marker::PhantomData;
use std::ptr::null;
use ark_ff::{Field, Zero};
use ark_poly::{multivariate, univariate, DenseMVPolynomial, Polynomial};
use ark_poly::multivariate::Term;
use bitvec::prelude::*;
use univariate::SparsePolynomial;
/*
SUM CHECK:
 */
fn main() {
    // Run the sum_check


    println!("SUCCES:)")
}






/*
STRUCTURAL PARTS:
 */
pub struct BooleanHypercube<F: Field> {
    n: u32,
    current: u64,
    _field: PhantomData<F>,
}


impl<F: Field> Iterator for BooleanHypercube<F> {
    type Item = Vec<F>;

    fn next(&mut self) -> Option<Self::Item> {
        // Check if you have reached the last bit
        if self.current == 2u64.pow(self.n) {
            return None;
        } else {
            // Make u64 to a vector for each byte (8 long)
            let vec = self.current.to_le_bytes();

            // Takes the vector, and turns it into bits (true or false)
            // 'unwrap()' because try_from_slice can fail
            let slice: &BitSlice<u8> = BitSlice::try_from_slice(&vec).unwrap();
            self.current += 1;

            // Map the values from Booleans to 0 and 1.
            // Return the final vector, the next number represented as a bit-string (vector of 0 and 1).
            return Some(slice.iter().take(self.n as usize)
                         .map(|f| match *f {
                            false => F::zero(),
                            true  => F::one(), })
                         .collect(),
            );
        }
    }
}



/*
Turn a multivariate polynomial into a univariate polynomial

@param poly: Multivariate-Polynomium we want to make Univariate
@param j: index
@param at: a 'read-only'-slice of the previous determined values for variables up to 'j'
*/
fn multi_to_univariate_xj<F: Field, P: DenseMVPolynomial<F>>(poly: &P, j: usize, at: &[F],)
-> SparsePolynomial<F> {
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
    return result;
}


