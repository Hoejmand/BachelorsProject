// Defines the (2k_i+1)-variate polynomial
// Should use multilinear extensions to do so
// Should use some implementation of the add and mult functions

use std::ops::Mul;
use ark_bls12_381::Fr;
use ark_poly::DenseMultilinearExtension;
use ark_poly::MultilinearExtension;
use ark_ff::Field;
use ark_std::rand::Rng;



// Takes a function and its number of variables, evaluates all of its possible boolean
// inputs and uses the ark-library to construct the MLE for the function
pub fn compute_MLE<F:Field, Func> (f: Func, num_vars: usize) -> DenseMultilinearExtension<F>
    where Func: Fn(&[u64]) -> F {

    // Computes the number of evaluations by bitwise shifting to the left starting from 1
    let mut evaluations: Vec<F> = Vec::with_capacity(1 << num_vars);

    // Iterates over all evaluations
    for i in 0..1 << num_vars {
        let mut input = Vec::with_capacity(num_vars);
        for j in 0..num_vars {
            // Shifting the j'th bit to the last position, and AND's the number with 1
            // Example: 0 1 0 -> 0 0 0 (we shift two positions to the right)
            // Applies AND:  0 0 0 -> 0 0 1 becomes 0 0 0 (0)
            // 0 is then pushed as the j'th value in the input vector.
            input.push((i >> j) & 1);
        }
        // All of these vectors gets pushed to the evaluations of size 2^n

        evaluations.push(f(&input));
    }

    // The ark-library makes the MLE with the parameters given
    DenseMultilinearExtension::from_evaluations_vec(num_vars, evaluations)
}