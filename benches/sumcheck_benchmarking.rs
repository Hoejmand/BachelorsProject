use ark_ff::{Field, Zero};
use criterion::{BatchSize, BenchmarkId, Criterion, black_box, criterion_group, criterion_main};
use ark_std::rand::{SeedableRng, rngs::StdRng};
use ark_test_curves::bls12_381::Fr;
use rust_implementation::sum_check::{run_optimized_sumcheck_protocol, run_sumcheck_protocol, SumCheckPoly}; // TODO ADD OPTIMIZED SUMCHECK PROTOCOL
use ark_poly::{multivariate::Term, multivariate::{SparsePolynomial, SparseTerm}, DenseMVPolynomial};
use ark_std::UniformRand;
use rand::Rng;
use rust_implementation::sum_check::prover::Prover;
use rust_implementation::sum_check::optimized_prover::OptimizedProver;
use rust_implementation::sum_check::verifier::{Verifier, VerifierRoundResult};


// ── Sweep parameters ────────────────────────────────────────────────────────

/// Every combination in this struct becomes a benchmark row.
/// Add a new const array to widen the sweep; nothing else changes.
struct SweepConfig {
    num_vars:   &'static [usize],
    max_degree: &'static [usize],
    num_terms:  &'static [usize],
    poly_seeds: &'static [u64],
}

const SWEEP: SweepConfig = SweepConfig {
    num_vars:   &[4, 6, 8, 10, 12, 14, 16, 18, 20],
    max_degree: &[1, 2, 4, 6, 8, 12],
    num_terms:  &[1, 5, 10, 50, 100, 500, 1000],
    poly_seeds: &[42, 123, 777],
};


// Shared criterion settings

const CHALLENGE_SEED: u64 = 456;
const TARGET_SECS:    u64 = 20;
const SAMPLE_SIZE:    usize = 50;

// ── Protocol abstraction ─────────────────────────────────────────────────────
// Adding a new variant = add a new closure/function here; sweep code untouched.

type TestPoly = SparsePolynomial<Fr, SparseTerm>;

type ProtocolFn = fn(TestPoly, TestPoly, usize, &mut StdRng);

// Baseline takes p and q as parameter, but uses multiply_polys to create g and use in the non-optimized sumcheck
const PROTOCOLS: &[(&str, ProtocolFn)] = &[
    ("baseline",  |p,q, nv, rng| { run_sumcheck_protocol(multiply_polys(&p,&q), nv, rng); }),
    ("optimized", |p,q, nv, rng| { run_optimized_sumcheck_protocol(p, q, nv, rng); }), // TODO
];


// —— HELPERS ————————————————————————————————————————————————————————————————

/// Reuse of the function from sum_check/tests.rs
/// just re-adjusted to fit better
fn random_polynomial<F: Field>(
    num_vars: usize,
    max_degree: usize,
    num_terms: usize,
    rng: &mut StdRng,
) -> SparsePolynomial<F, SparseTerm> {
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
    SparsePolynomial::from_coefficients_slice(num_vars, &random_terms)
}

/// MADE BY ***CHATGPT***
fn prepare_prover_for_round(g: &TestPoly, round: usize) -> (Prover<Fr, TestPoly>, Fr) {
    let mut prover = Prover::new(g.clone());
    let c_1 = prover.c_1();
    let mut verifier = Verifier::new(g.num_vars, c_1, g.degree_bounds());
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




// ── Full-protocol comparison sweep ──────────────────────────────────────────

fn bench_full_protocol(c: &mut Criterion) {
    // Vary num_vars with fixed degree/terms to isolate exponential scaling.
    // Fixed: degree=4, terms=10, seed=123 (matches your existing baseline).
    let fixed_deg   = 4;
    let fixed_terms = 10;
    let fixed_seed  = 123u64;

    for (protocol_name, protocol_fn) in PROTOCOLS {
        let mut group = c.benchmark_group(format!("sumcheck/full_protocol/{protocol_name}"));
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE);

        for &nv in SWEEP.num_vars {
            let (p,q) = make_poly_pair(nv, fixed_deg, fixed_terms, fixed_seed);
            let id = BenchmarkId::new(
                format!("deg{fixed_deg}_t{fixed_terms}"),
                format!("{nv}v"),
            );
            group.bench_with_input(id, &nv, |b, &nv| {
                b.iter_batched(
                    || {
                        (p.clone(), q.clone(),StdRng::seed_from_u64(CHALLENGE_SEED))
                    },
                    |(p,q, mut rng)| protocol_fn(black_box(p),black_box(q), nv, &mut rng),
                    BatchSize::SmallInput,
                );
            });
        }
        group.finish();
    }
}

// ── Degree scaling (num_vars and terms fixed) ────────────────────────────────

fn bench_degree_scaling(c: &mut Criterion) {
    let fixed_vars  = 10;
    let fixed_terms = 20;

    for (protocol_name, protocol_fn) in PROTOCOLS {
        let mut group = c.benchmark_group(
            format!("sumcheck/full_protocol/{protocol_name}/degree_sweep")
        );
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE);

        for &deg in SWEEP.max_degree {
            let (p,q) = make_poly_pair(fixed_vars, deg, fixed_terms, 123);
            group.bench_with_input(
                BenchmarkId::from_parameter(format!("{deg}d")),
                &deg,
                |b, _| {
                    b.iter_batched(
                        || (p.clone(),q.clone(), StdRng::seed_from_u64(CHALLENGE_SEED)),
                        |(p,q, mut rng)| protocol_fn(black_box(p),black_box(q), fixed_vars, &mut rng),
                        BatchSize::SmallInput,
                    );
                },
            );
        }
        group.finish();
    }
}

// ── Terms / sparsity sweep ───────────────────────────────────────────────────

fn bench_terms_scaling(c: &mut Criterion) {
    let fixed_vars = 10;
    let fixed_deg  = 4;

    for (protocol_name, protocol_fn) in PROTOCOLS {
        let mut group = c.benchmark_group(
            format!("sumcheck/full_protocol/{protocol_name}/terms_sweep")
        );
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE);

        for &terms in SWEEP.num_terms {
            let (p,q) = make_poly_pair(fixed_vars, fixed_deg, terms, 123);
            group.bench_with_input(
                BenchmarkId::from_parameter(format!("{terms}t")),
                &terms,
                |b, _| {
                    b.iter_batched(
                        || (p.clone(), q.clone(),StdRng::seed_from_u64(CHALLENGE_SEED)),
                        |(p,q, mut rng)| protocol_fn(black_box(p),black_box(q), fixed_vars, &mut rng),
                        BatchSize::SmallInput,
                    );
                },
            );
        }
        group.finish();
    }
}

// ── Seed variance (robustness check) ────────────────────────────────────────
// Run once at the "standard" config across multiple poly seeds.
// This gives you variance bars for the paper.

fn bench_seed_variance(c: &mut Criterion) {
    let nv    = 10;
    let deg   = 4;
    let terms = 10;

    let mut group = c.benchmark_group("sumcheck/seed_variance");
    group
        .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
        .sample_size(SAMPLE_SIZE);

    for &seed in SWEEP.poly_seeds {
        let (p,q) = make_poly_pair(nv, deg, terms, seed);
        for (protocol_name, protocol_fn) in PROTOCOLS {
            group.bench_with_input(
                BenchmarkId::new(*protocol_name, format!("seed{seed}")),
                &seed,
                |b, _| {
                    b.iter_batched(
                        || (p.clone(),q.clone(), StdRng::seed_from_u64(CHALLENGE_SEED)),
                        |(p,q, mut rng)| protocol_fn(black_box(p),black_box(q), nv, &mut rng),
                        BatchSize::SmallInput,
                    );
                },
            );
        }
    }
    group.finish();
}

// ── Per-round breakdown (kept from your original, extended for both protocols) ──

fn bench_prover_rounds(c: &mut Criterion) {
    // identical to your current bench but also sweeps num_vars
    for &nv in &[8usize, 12, 16] {   // 3 representative sizes
        let (p,q) = make_poly_pair(nv, 4, 10, 123);
        let g = multiply_polys(&p,&q);

        // Implementation for non-optimized version
        let mut group = c.benchmark_group(
            format!("sumcheck/prover/round/{nv}v")
        );
        group.measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE);

        for round in 0..nv {
            group.bench_with_input(
                BenchmarkId::from_parameter(round),
                &round,
                |b, &round| {
                    b.iter_batched(
                        || prepare_prover_for_round(&g, round),
                        |(mut prover, r_prev)| {
                            black_box(prover.round(black_box(r_prev), round))
                        },
                        BatchSize::SmallInput,
                    );
                },
            );
        }
        group.finish();

        // Optimized version
        let mut group = c.benchmark_group(format!("sumcheck/optimized_prover/round/optimized/{nv}v"));
        group.measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE);
        for round in 0..nv {
            group.bench_with_input(BenchmarkId::from_parameter(round), &round, |b, &round| {
                b.iter_batched(
                    || prepare_optimized_prover_for_round(&p, &q, round),
                    |(mut prover, r_prev)| black_box(prover.round(black_box(r_prev), round)),
                    BatchSize::SmallInput,
                );
            });
        }
        group.finish();
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn make_poly(nv: usize, deg: usize, terms: usize, seed: u64) -> TestPoly {
    let mut rng = StdRng::seed_from_u64(seed);
    random_polynomial::<Fr>(nv, deg, terms, &mut rng)
}
// -- Optimized version relveant methods -----------
fn make_poly_pair(nv: usize, deg: usize, terms: usize, seed: u64) -> (TestPoly, TestPoly) {
    let mut rng = StdRng::seed_from_u64(seed);
    let p = random_polynomial::<Fr>(nv, deg, terms, &mut rng);
    let q = random_polynomial::<Fr>(nv, deg, terms, &mut rng);
    (p, q)
}

fn prepare_optimized_prover_for_round(p: &TestPoly, q: &TestPoly, round: usize) -> (OptimizedProver<Fr, TestPoly>, Fr) {
    let mut prover = OptimizedProver::new(p.clone(), q.clone());
    let c_1 = prover.c_1();

    // Computes the degree
    let deg_p = prover.p.degree_bounds();
    let deg_q = prover.q.degree_bounds();

    // elementwise sum → degree of product
    let deg_g: Vec<usize> = deg_p
        .iter()
        .zip(deg_q.iter())
        .map(|(a, b)| a + b)
        .collect();

    let mut verifier = Verifier::new(p.num_vars, c_1, deg_g);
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


// MULT method for polys
fn multiply_polys(p: &TestPoly, q: &TestPoly) -> TestPoly {
    let num_vars = p.num_vars.max(q.num_vars);
    let mut terms = Vec::new();

    for (coeff_p, term_p) in p.terms() {
        for (coeff_q, term_q) in q.terms() {
            let new_coeff = *coeff_p * coeff_q;
            let new_term = merge_terms(term_p, term_q);
            terms.push((new_coeff, new_term));
        }
    }

    SparsePolynomial::from_coefficients_vec(num_vars, terms)
}
// Helper for MULT
fn merge_terms(a: &SparseTerm, b: &SparseTerm) -> SparseTerm {
    let mut map: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (var, exp) in a.iter().chain(b.iter()) {
        *map.entry(*var).or_insert(0) += exp;
    }
    let mut merged: Vec<(usize, usize)> = map.into_iter().collect();
    merged.sort_by_key(|(var, _)| *var);
    SparseTerm::new(merged)
}





// ── Criterion wiring ─────────────────────────────────────────────────────────

criterion_group!(
    benches,
    bench_full_protocol,
    bench_degree_scaling,
    bench_terms_scaling,
    bench_seed_variance,
    bench_prover_rounds,
);
criterion_main!(benches);

/* ********************************* Previous ******************************


use ark_ff::{Field, Zero};
use ark_poly::{
    multivariate::Term,
    DenseMVPolynomial, Polynomial,
    multivariate::{SparsePolynomial, SparseTerm},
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


type TestPoly = SparsePolynomial<Fr, SparseTerm>;

/// Reuse of the function from sum_check/tests.rs
/// just re-adjusted to fit better
fn random_polynomial<F: Field>(
    num_vars: usize,
    max_degree: usize,
    num_terms: usize,
    rng: &mut StdRng,
) -> SparsePolynomial<F, SparseTerm> {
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

    SparsePolynomial::from_coefficients_slice(num_vars, &random_terms)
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

    rust_implementation::sum_check::run_sumcheck_rounds(prover, verifier, &mut rng).unwrap().random_point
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


    // Preparation for the prover (creating a prover)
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



 */