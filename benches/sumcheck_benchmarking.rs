use ark_ff::{Field, Zero};
use ark_poly::{
    multivariate::Term,
    DenseMVPolynomial, Polynomial,
    multivariate::{SparsePolynomial as MvSparsePolynomial, SparseTerm},
};
use ark_std::rand::{Rng, SeedableRng, rngs::StdRng};
use ark_test_curves::bls12_381::Fr;
use criterion::{BatchSize, BenchmarkId, Criterion, black_box, criterion_group, criterion_main};

use rust_implementation::sum_check::{
    SumCheckPoly, prover::Prover, run_sumcheck_protocol,
    verifier::{Verifier, VerifierRoundResult},
};

const NUM_VARS: usize = 8;
const MAX_DEGREE: usize = 4;
const NUM_TERMS: usize = 10;
const POLY_SEED: u64 = 123;
const CHALLENGE_SEED: u64 = 456;
const TARGET_TIME: u64 = 20;
const SAMPLE_SIZE: usize = 30;


type TestPoly = MvSparsePolynomial<Fr, SparseTerm>;

/// Reuse of the function from sum_check/tests.rs
/// just re-adjusted to fit better
fn random_polynomial<F: Field>(
    num_vars: usize,
    max_degree: usize,
    num_terms: usize,
    rng: &mut StdRng,
) -> MvSparsePolynomial<F, SparseTerm> {
    let mut random_terms = Vec::with_capacity(num_terms);
    random_terms.push((F::rand(rng), SparseTerm::new(vec![])));

    for _ in 1..num_terms {
        let term_vec: Vec<(usize, usize)> = (0..num_vars)
            .filter_map(|i| {
                if rng.gen_bool(0.5) {
                    Some((i, rng.gen_range(1..=max_degree)))
                } else {
                    None
                }
            })
            .collect();

        random_terms.push((F::rand(rng), SparseTerm::new(term_vec)));
    }

    MvSparsePolynomial::from_coefficients_slice(num_vars, &random_terms)
}

fn benchmark_poly() -> TestPoly {
    let mut rng = StdRng::seed_from_u64(POLY_SEED);
    random_polynomial::<Fr>(NUM_VARS, MAX_DEGREE, NUM_TERMS, &mut rng)
}



// MADE BY ***CHATGPT***
fn prepare_prover_for_round(g: &TestPoly, round: usize) -> (Prover<Fr, TestPoly>, Fr) {
    let mut prover = Prover::new(g.clone());
    let c_1 = prover.c_1();
    let mut verifier = Verifier::new(NUM_VARS, c_1, g.degree_bounds());
    let mut rng = StdRng::seed_from_u64(CHALLENGE_SEED);
    let mut r_prev = Fr::zero();

    for j in 0..round {
        let g_j = prover.round(r_prev, j);
        match verifier.round(g_j, j, &mut rng).unwrap() {
            VerifierRoundResult::JthRound(r_j) => r_prev = r_j,
            VerifierRoundResult::FinalRound(_) => unreachable!("round setup ended too early"),
        }
    }

    (prover, r_prev)
}


// MADE BY ***CHATGPT***
fn prepare_verifier_for_round(
    g: &TestPoly,
    round: usize,
) -> (Verifier<Fr>, ark_poly::univariate::SparsePolynomial<Fr>, StdRng) {
    let mut prover = Prover::new(g.clone());
    let c_1 = prover.c_1();
    let mut verifier = Verifier::new(NUM_VARS, c_1, g.degree_bounds());
    let mut rng = StdRng::seed_from_u64(CHALLENGE_SEED);
    let mut r_prev = Fr::zero();

    for j in 0..round {
        let g_j = prover.round(r_prev, j);
        match verifier.round(g_j, j, &mut rng).unwrap() {
            VerifierRoundResult::JthRound(r_j) => r_prev = r_j,
            VerifierRoundResult::FinalRound(_) => unreachable!("round setup ended too early"),
        }
    }

    let g_j = prover.round(r_prev, round);
    (verifier, g_j, rng)
}


// MADE BY ***CHATGPT***
fn prepare_round_prefix(g: &TestPoly, round: usize) -> Vec<Fr> {
    if round == 0 {
        Vec::new()
    } else {
        let mut prefix = Vec::with_capacity(round);
        let mut prover = Prover::new(g.clone());
        let c_1 = prover.c_1();
        let mut verifier = Verifier::new(NUM_VARS, c_1, g.degree_bounds());
        let mut rng = StdRng::seed_from_u64(CHALLENGE_SEED);
        let mut r_prev = Fr::zero();

        for j in 0..round {
            let g_j = prover.round(r_prev, j);
            match verifier.round(g_j, j, &mut rng).unwrap() {
                VerifierRoundResult::JthRound(r_j) => {
                    prefix.push(r_j);
                    r_prev = r_j;
                }
                VerifierRoundResult::FinalRound(_) => unreachable!("round setup ended too early"),
            }
        }

        prefix
    }
}

// MADE BY ***CHATGPT***
fn final_random_point(g: &TestPoly) -> Vec<Fr> {
    let mut prover = Prover::new(g.clone());
    let c_1 = prover.c_1();
    let verifier = Verifier::new(NUM_VARS, c_1, g.degree_bounds());
    let mut rng = StdRng::seed_from_u64(CHALLENGE_SEED);

    rust_implementation::sum_check::run_sumcheck_rounds(prover, verifier, &mut rng)
        .unwrap()
        .random_point
}



fn bench_sumcheck(c: &mut Criterion) {
    let g = benchmark_poly();

    // Full protocol
    // run_sumcheck_protocol()
    let mut full_group = c.benchmark_group("sumcheck/full_protocol");
    full_group.measurement_time(std::time::Duration::from_secs(TARGET_TIME)).sample_size(SAMPLE_SIZE);

    full_group.bench_function("8vars_deg4_terms10", |b| {
        b.iter(|| {
            let mut rng = StdRng::seed_from_u64(CHALLENGE_SEED);
            run_sumcheck_protocol(black_box(g.clone()), NUM_VARS, &mut rng);
        })
    });
    full_group.finish();


    // Preparation for the prover
    // Prover::new(...)
    let mut prover_new_group = c.benchmark_group("sumcheck/prover/new");
    prover_new_group.measurement_time(std::time::Duration::from_secs(TARGET_TIME)).sample_size(SAMPLE_SIZE);

    prover_new_group.bench_function("8vars", |b| {
        b.iter(|| Prover::new(black_box(g.clone())))
    });
    prover_new_group.finish();


    // Prover round
    let mut prover_group = c.benchmark_group("sum_check/prover/round");
    prover_group.measurement_time(std::time::Duration::from_secs(TARGET_TIME)).sample_size(SAMPLE_SIZE);
    for round in 0..NUM_VARS {
        prover_group.bench_with_input(BenchmarkId::from_parameter(round), &round, |b, &round| {
            b.iter_batched(
                || prepare_prover_for_round(&g, round),
                |(mut prover, r_prev)| black_box(prover.round(black_box(r_prev), round)),
                BatchSize::SmallInput,
            );
        });
    }
    prover_group.finish();

    // Conversion cost
    // to_univariate_in_round_j
    let mut conversion_group = c.benchmark_group("sum_check/multi_to_uni/to_univariate_in_round_j");
    conversion_group.measurement_time(std::time::Duration::from_secs(TARGET_TIME)).sample_size(SAMPLE_SIZE);
    for round in 0..NUM_VARS {
        conversion_group.bench_with_input(
            BenchmarkId::from_parameter(round),
            &round,
            |b, &round| {
                b.iter_batched(
                    || prepare_round_prefix(&g, round),
                    |prefix| black_box(g.to_univariate_in_round_j(round, black_box(&prefix))),
                    BatchSize::SmallInput,
                );
            },
        );
    }
    conversion_group.finish();

    // Verifier round
    let mut verifier_group = c.benchmark_group("sum_check/verifier/round");
    verifier_group.measurement_time(std::time::Duration::from_secs(TARGET_TIME)).sample_size(SAMPLE_SIZE);
    for round in 0..NUM_VARS {
        verifier_group.bench_with_input(BenchmarkId::from_parameter(round), &round, |b, &round| {
            b.iter_batched(
                || prepare_verifier_for_round(&g, round),
                |(mut verifier, g_j, mut rng)| {
                    black_box(verifier.round(black_box(g_j), round, &mut rng).unwrap())
                },
                BatchSize::SmallInput,
            );
        });
    }
    verifier_group.finish();

    // Polynomial evaluation
    // evaluate()
    let final_point = final_random_point(&g);
    let mut eval_group = c.benchmark_group("sumcheck/final_oracle_check");
    eval_group.measurement_time(std::time::Duration::from_secs(TARGET_TIME)).sample_size(SAMPLE_SIZE);

    eval_group.bench_function("evaluate_multivariate", |b| {
        b.iter(|| {
            Polynomial::evaluate(black_box(&g), black_box(&final_point))
        })
    });
    eval_group.finish();
}

criterion_group!(benches, bench_sumcheck);
criterion_main!(benches);
