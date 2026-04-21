use ark_ff::{Field};
use ark_poly::{
    multivariate::{self, SparseTerm, Term},
    DenseMVPolynomial,
};
use ark_std::rand::Rng;
use ark_test_curves::bls12_381::Fr;
use ark_std::test_rng;
use crate::sum_check::{run_optimized_sumcheck_protocol, run_sumcheck_protocol};

fn random_polynomium<R: Rng, F: Field>(l: usize, d: usize, rng: &mut R) -> multivariate::SparsePolynomial<F, SparseTerm> {
    let mut random_terms = Vec::new();
    let num_terms = rng.gen_range(2..20); // Random amount of terms

    // Add a constant term so it's not a zero polynomial
    random_terms.push((F::rand(rng), SparseTerm::new(vec![])));

    for _ in 1..num_terms {
        let term_vec: Vec<(usize, usize)> = (0..l)
            .filter_map(|i| {
                if rng.gen_bool(0.5) {
                    Some((i, rng.gen_range(1..=d)))
                } else {
                    None
                }
            })
            .collect();

        let term = SparseTerm::new(term_vec);
        let coeff = F::rand(rng);
        random_terms.push((coeff, term));
    }

    multivariate::SparsePolynomial::from_coefficients_slice(l, &random_terms)
}
#[test]
fn test_sumcheck_example_1() {
    let mut rng = test_rng();

    // g(x_0, x_1, x_2) = 2x_0^2 + x_0*x_2 + x_1
    let num_vars = 3;
    //                     COEFF                            (Index, Power)
    let term1 = (Fr::from(2u32), SparseTerm::new(vec![(0, 2)]));
    let term2 = (Fr::from(1u32), SparseTerm::new(vec![(0, 1), (2, 1)]));
    let term3 = (Fr::from(1u32), SparseTerm::new(vec![(1, 1)]));

    let g = multivariate::SparsePolynomial::from_coefficients_slice(
        num_vars,
        &[term1, term2, term3]
    );

    run_sumcheck_protocol(g, num_vars, &mut rng);
    println!("");
    println!("***************************************");
    println!("***************************************");
    println!("************** TESTING ****************");
    println!("***************************************");
    println!("***************************************");
    println!("Test_1, Succeded");
}

#[test]
fn test_sumcheck_example_2_multiplicative() {
    let mut rng = test_rng();

    // g(x_0, x_1, x_2) = 5 * x_0 * x_1 * x_2
    let num_vars = 3;
    let term = (Fr::from(5u32), SparseTerm::new(vec![(0, 1), (1, 1), (2, 1)]));

    let g = multivariate::SparsePolynomial::from_coefficients_slice(
        num_vars,
        &[term]
    );

    run_sumcheck_protocol(g, num_vars, &mut rng);
    println!("Test_2, Succeded");
}


#[test]
fn test_sumcheck_random_prover_verifier() {
    let mut rng = test_rng();

    // Run 50 iterations of random sumchecks
    for _ in 0..50 {
        let num_vars = rng.gen_range(1..11);
        let max_degree = rng.gen_range(1..7);

        let g = random_polynomium::<_, Fr>(num_vars, max_degree, &mut rng);

        // run the full protocol
        run_sumcheck_protocol(g, num_vars, &mut rng);
    }
    println!("*************************************");
    println!("Multiple Tests:");
    println!("Verified 50 random polynomials (With at most 10 vars, and max degree of 6)");
}


#[test]
fn test_optimized_simple() {
    let mut rng = test_rng();

    // g(x_0, x_1, x_2) = 2x_0^2 + x_0*x_2 + x_1
    let num_vars = 3;
    //                     COEFF                            (Index, Power)

    // Constructs terms for p
    let term1 = (Fr::from(2u32), SparseTerm::new(vec![(0, 1)]));
    let term2 = (Fr::from(1u32), SparseTerm::new(vec![(0, 1), (2, 1)]));
    let term3 = (Fr::from(1u32), SparseTerm::new(vec![(1, 1)]));

    // Constructs terms for q
    let term4 = (Fr::from(4u32), SparseTerm::new(vec![(0, 1)]));
    let term5 = (Fr::from(3u32), SparseTerm::new(vec![(0, 1), (2, 1)]));
    let term6 = (Fr::from(2u32), SparseTerm::new(vec![(1, 1)]));


    // Constructs multilinear polynomials p and q
    let p = multivariate::SparsePolynomial::from_coefficients_slice(
        num_vars,
        &[term1, term2, term3]
    );
    let q = multivariate::SparsePolynomial::from_coefficients_slice(
        num_vars,
        &[term4, term5, term6]
    );

    run_optimized_sumcheck_protocol(p, q, num_vars, &mut rng);
}

#[test]
fn test_optimized_linear_only() {
    let mut rng = test_rng();
    let num_vars = 3;

    // p(x0, x1, x2) = x0 + x1 + x2
    let term1 = (Fr::from(1u32), SparseTerm::new(vec![(0, 1)]));
    let term2 = (Fr::from(1u32), SparseTerm::new(vec![(1, 1)]));
    let term3 = (Fr::from(1u32), SparseTerm::new(vec![(2, 1)]));

    // q(x0, x1, x2) = x0 + x1 + x2
    let term4 = (Fr::from(1u32), SparseTerm::new(vec![(0, 1)]));
    let term5 = (Fr::from(1u32), SparseTerm::new(vec![(1, 1)]));
    let term6 = (Fr::from(1u32), SparseTerm::new(vec![(2, 1)]));

    let p = multivariate::SparsePolynomial::from_coefficients_slice(num_vars, &[term1, term2, term3]);
    let q = multivariate::SparsePolynomial::from_coefficients_slice(num_vars, &[term4, term5, term6]);

    // g = (x0+x1+x2)^2, sum over {0,1}^3:
    // Points where sum=0: (0,0,0)        -> g=0
    // Points where sum=1: (1,0,0),(0,1,0),(0,0,1) -> g=1 each, total=3
    // Points where sum=2: (1,1,0),(1,0,1),(0,1,1) -> g=4 each, total=12
    // Points where sum=3: (1,1,1)        -> g=9
    // c_1 = 0 + 3 + 12 + 9 = 24
    run_optimized_sumcheck_protocol(p, q, num_vars, &mut rng);
}

#[test]
fn test_optimized_constants() {
    let mut rng = test_rng();
    let num_vars = 3;

    // p(x0, x1, x2) = 3*x0 + 2
    let term1 = (Fr::from(3u32), SparseTerm::new(vec![(0, 1)]));
    let term2 = (Fr::from(2u32), SparseTerm::new(vec![])); // constant term

    // q(x0, x1, x2) = 5*x1 + 1
    let term3 = (Fr::from(5u32), SparseTerm::new(vec![(1, 1)]));
    let term4 = (Fr::from(1u32), SparseTerm::new(vec![])); // constant term

    let p = multivariate::SparsePolynomial::from_coefficients_slice(num_vars, &[term1, term2]);
    let q = multivariate::SparsePolynomial::from_coefficients_slice(num_vars, &[term3, term4]);

    // g = (3*x0+2)*(5*x1+1), sum over {0,1}^3:
    // x2 contributes factor of 2 (appears in neither p nor q)
    // (x0=0,x1=0): 2*1=2,  (x0=1,x1=0): 5*1=5
    // (x0=0,x1=1): 2*6=12, (x0=1,x1=1): 5*6=30
    // each repeated twice for x2 in {0,1}
    // c_1 = 2*(2 + 5 + 12 + 30) = 98
    run_optimized_sumcheck_protocol(p, q, num_vars, &mut rng);
}

#[test]
fn test_optimized_more_vars() {
    let mut rng = test_rng();
    let num_vars = 4;

    // p(x0,x1,x2,x3) = x0*x1 + x2
    let term1 = (Fr::from(1u32), SparseTerm::new(vec![(0, 1), (1, 1)]));
    let term2 = (Fr::from(1u32), SparseTerm::new(vec![(2, 1)]));

    // q(x0,x1,x2,x3) = x1*x2 + x3
    let term3 = (Fr::from(1u32), SparseTerm::new(vec![(1, 1), (2, 1)]));
    let term4 = (Fr::from(1u32), SparseTerm::new(vec![(3, 1)]));

    let p = multivariate::SparsePolynomial::from_coefficients_slice(num_vars, &[term1, term2]);
    let q = multivariate::SparsePolynomial::from_coefficients_slice(num_vars, &[term3, term4]);

    // g = (x0*x1 + x2)*(x1*x2 + x3), sum over {0,1}^4
    // Just run the protocol — correctness verified by final assert in run_optimized_sumcheck_protocol
    run_optimized_sumcheck_protocol(p, q, num_vars, &mut rng);
}