// Defines the (2k_i+1)-variate polynomial
// Should use multilinear extensions to do so
// Should use some implementation of the add and mult functions

use ark_poly::DenseMultilinearExtension;
use ark_poly::MultilinearExtension;
use ark_ff::Field;


// Takes a boolean function as input (that is the binary mapping from gates to values)
// Converts this into its respective MLE
// Note: Do NOT exceed 20 variables
pub fn compute_MLE<F:Field, Func> (f: Func, num_vars: usize) -> DenseMultilinearExtension<F>
    where Func: Fn(&[u64]) -> F {

    // Computes the number of evaluations by bitwise shifting to the left starting from 1
    let mut evaluations: Vec<F> = Vec::with_capacity(1 << num_vars);

    // Iterates over all evaluations
    for i in 0..1 << num_vars {
        let mut input = Vec::with_capacity(num_vars);
        for j in 0..num_vars {
            // Shifting the j'th bit to the last position, and applies the AND operation on the number and 1
            // Example: 0 1 0 -> 0 0 0 (we shift two positions to the right)
            // Applies AND:  0 0 0 -> 0 0 1 becomes 0 0 0 (0)
            // 0 is then pushed as the j'th value in the input vector.
            input.push((i >> j) & 1);
        }
        // All of these vectors gets pushed to the evaluations of size 2^n
        evaluations.push(f(&input));
    }
    // The ark-library makes the MLE with the parameters given
    // However, the MLE returned from this call stores 2^n evaluations in a vector (n = number of variables)
    // It then computes evaluations on other than boolean inputs "on the fly"
    println!("Evaluations: {:?}", evaluations);
    println!("num_vars: {:?}", num_vars);
    DenseMultilinearExtension::from_evaluations_vec(num_vars, evaluations)
}








pub struct W<F: Field> {
    add_i: DenseMultilinearExtension<F>,
    mul_i: DenseMultilinearExtension<F>,
    w_b: DenseMultilinearExtension<F>,
    w_c: DenseMultilinearExtension<F>,
}

impl<F: Field> W<F> {
    pub fn new(
        add_i: DenseMultilinearExtension<F>,
        mul_i: DenseMultilinearExtension<F>,
        w_b: DenseMultilinearExtension<F>,
        w_c: DenseMultilinearExtension<F>,
    ) -> Self {
        Self { add_i, mul_i, w_b, w_c, }
    }


}