use ark_bls12_381::Fr;
use ark_ff::Zero;
use ark_serialize::{CanonicalSerialize, Compress};
use ark_std::rand::{rngs::StdRng, SeedableRng};
use ark_std::UniformRand;
use criterion::{criterion_group, criterion_main, BatchSize, BenchmarkId, Criterion, Throughput};
use rust_implementation::gkr::circuit::{count_gates, create_random_circuit, find_all_widths, find_max_width, Circuit};
use rust_implementation::gkr::optimized_prover::{
    OptimizedLayerSumcheckProver, OptimizedProver as OptimizedGkrProver,
};
use rust_implementation::gkr::custom_circuit;
use rust_implementation::gkr::prover::{GkrLayerProver, LayerSumcheckProver, Prover as GkrProver};
use rust_implementation::gkr::verifier::{LayerVerification, Verifier as GkrVerifier};
use rust_implementation::gkr::{run_gkr_protocol, run_optimized_gkr_protocol};
use rust_implementation::sum_check::verifier::{
    FinalRound, Verifier as SumCheckVerifier, VerifierRoundResult,
};
use std::hint::black_box;
use rust_implementation::gkr::custom_circuit::create_custom_circuit;
// ── Sweep parameters ────────────────────────────────────────────────────────

struct SweepConfig {
    depths: &'static [usize],
    max_widths: &'static [usize],
    circuit_seeds: &'static [u64],
    input_seeds: &'static [u64],
    gate_count_seeds: &'static [u64],
    gate_37_seeds: &'static [u64],
    custom_circuits: &'static [(&'static str, &'static [usize])],

}

const SWEEP: SweepConfig = SweepConfig {
    depths: &[4, 8, 12, 16, 24, 32, 64],
    max_widths: &[4, 8, 16, 24, 32, 64],
    circuit_seeds: &[123, 456, 789],
    input_seeds: &[1, 2, 3],
    gate_count_seeds: &[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20],
    gate_37_seeds: &[4,13,15],
    custom_circuits: &[
        /*("flat",        &[1, 2, 4, 6, 6, 6, 6, 6, 6, 6]),   // 49
        ("bell",        &[1, 2, 4, 6, 8, 8, 8, 6, 4, 2]),   // 49
        ("ramp_up",     &[1, 2, 3, 4, 5, 5, 6, 7, 8, 8]),   // 49
        ("ramp_down",   &[1, 2, 4, 8, 8, 7, 6, 5, 4, 4]),   // 49
        ("late_spike",  &[1, 2, 3, 4, 4, 5, 6, 7, 8, 9]),   // 49
        ("early_spike", &[1, 2, 4, 8, 8, 8, 7, 5, 4, 2]),   // 49
        ("sawtooth",    &[1, 2, 4, 3, 6, 4, 8, 5, 10, 6]),  // 49
        ("front_heavy", &[1, 2, 4, 8, 8, 7, 5, 5, 5, 4]),   // 49
        ("back_heavy",  &[1, 2, 2, 3, 3, 5, 6, 8, 9, 10]),  // 49*/

        // --- Theory 1: does position matter even when max width ≤ 8? ---
        // If back_heavy_mw8 is slow → position wins regardless of width threshold
        ("back_heavy_mw8",     &[1, 2, 4, 5, 6, 7, 8, 8, 8, 8]),  // 49 gates, max=8, back-loaded
        ("back_heavy_mw8_v2",  &[1, 2, 3, 4, 7, 8, 8, 8, 8, 8]),  // 49 gates, max=8, even more back-loaded
        // If front_heavy_mw10 is fast → position wins even with high max width
        ("front_heavy_mw10",   &[1, 2, 4, 8, 10, 8, 6, 5, 5, 5]), // 49 gates, max=10, front-loaded
        ("front_heavy_mw10_v2",&[1, 2, 4, 8, 10, 9, 7, 5, 3, 3]), // 49 gates, max=10, sharper front spike

        // --- Theory 3: same late-spike shape, sweep max width 6→10, gates=43 ---
        // Isolates whether cost grows smoothly or cliffs at a threshold
        ("late_spike_mw6",     &[1, 2, 4, 6, 6, 6, 6, 6, 6, 6]),  // 43 gates, max=6
        ("late_spike_mw7",     &[1, 2, 3, 4, 5, 7, 7, 7, 7, 7]),  // 43 gates, max=7
        ("late_spike_mw8",     &[1, 2, 3, 4, 5, 6, 6, 8, 8, 8]),  // 43 gates, max=8
        ("late_spike_mw9",     &[1, 2, 3, 4, 5, 6, 6, 7, 9, 9]),  // 43 gates, max=9
        ("late_spike_mw10",    &[1, 2, 3, 4, 5, 5, 6, 7, 10, 10]),// 43 gates, max=10

        // --- Theory 4: one big spike vs spread-out mass near input, gates=49 ---
        // Does the max width of any single layer dominate, or is total back-mass what matters?
        ("one_spike_end",      &[1, 2, 3, 5, 6, 7, 7, 9, 9, 9]),  // 49 gates, one spike of 9 at end
        ("three_medium_end",   &[1, 2, 4, 7, 8, 8, 7, 6, 6, 6]),  // 49 gates, spread mass, max=8
    ],
};

const CHALLENGE_SEED: u64 = 456;
const TARGET_SECS: u64 = 60;
const SAMPLE_SIZE: usize = 50;

// ── Protocol abstraction ────────────────────────────────────────────────────

type ProtocolFn = fn(Circuit, Vec<Fr>, &mut StdRng);

const PROTOCOLS: &[(&str, ProtocolFn)] = &[
    ("baseline", run_baseline_protocol),
    ("optimized", run_optimized_protocol),
];

#[derive(Clone, Copy)]
enum ProtocolVariant {
    Baseline,
    Optimized,
}

#[derive(Clone)]
struct GkrCase {
    circuit: Circuit,
    input: Vec<Fr>,
    depth: usize,
    max_width: usize,
}

#[derive(Clone)]
struct PrefixState {
    m_i: Fr,
    r_i: Vec<Fr>,
}

// ── Helpers ─────────────────────────────────────────────────────────────────

fn run_baseline_protocol(circuit: Circuit, input: Vec<Fr>, rng: &mut StdRng) {
    run_gkr_protocol(circuit, input, rng).expect("baseline GKR protocol should succeed");
}

fn run_optimized_protocol(circuit: Circuit, input: Vec<Fr>, rng: &mut StdRng) {
    run_optimized_gkr_protocol(circuit, input, rng).expect("optimized GKR protocol should succeed");
}

fn make_case(depth: usize, max_width: usize, circuit_seed: u64, input_seed: u64) -> GkrCase {
    let circuit_rng = StdRng::seed_from_u64(circuit_seed);
    let circuit = create_random_circuit(depth, max_width, circuit_rng);

    let mut input_rng = StdRng::seed_from_u64(input_seed);
    let input = (0..max_width).map(|_| Fr::rand(&mut input_rng)).collect();

    GkrCase {
        circuit,
        input,
        depth,
        max_width,
    }
}

fn make_custom_case(widths: &[usize], input_seed: u64) -> GkrCase {
    let circuit_seed = 123;
    let circuit_rng = StdRng::seed_from_u64(circuit_seed);
    let circuit = create_custom_circuit(widths.to_vec(), circuit_rng)
        .expect("Invalid widths");

    let depth = widths.len();
    let max_width = *widths.iter().max().unwrap();

    let mut input_rng = StdRng::seed_from_u64(input_seed);
    let input = (0..max_width).map(|_| Fr::rand(&mut input_rng)).collect();

    GkrCase { circuit, input, depth, max_width }
}

fn interesting_layers(depth: usize) -> Vec<usize> {
    let mut layers = vec![0, depth / 2, depth.saturating_sub(1)];
    layers.sort_unstable();
    layers.dedup();
    layers
}

fn top_claim(case: &GkrCase) -> Fr {
    let prover = GkrProver::new(case.circuit.clone(), case.input.clone());
    *prover
        .evaluated_circuit
        .first()
        .and_then(|layer| layer.first())
        .expect("circuit should contain at least one output gate")
}

fn prepare_prefix_state(case: &GkrCase, target_layer: usize) -> PrefixState {
    let prover = GkrProver::new(case.circuit.clone(), case.input.clone());
    let mut verifier = GkrVerifier::new(case.circuit.clone(), case.input.len());
    let mut rng = StdRng::seed_from_u64(CHALLENGE_SEED);

    let mut m_i = *prover
        .evaluated_circuit
        .first()
        .and_then(|layer| layer.first())
        .expect("circuit should contain at least one output gate");
    let mut r_i = Vec::new();

    for layer in 0..target_layer {
        let mut layer_prover = prover.prove_layer(layer, r_i.clone());
        let layer_check = verifier
            .verify_layer(layer, m_i, &r_i, &mut layer_prover, &mut rng)
            .expect("prefix verification should succeed");
        let q = layer_prover.build_q(&layer_check.b_star, &layer_check.c_star);

        verifier
            .line_trick(
                q,
                layer_check.b_star,
                layer_check.c_star,
                layer_check.w_b,
                layer_check.w_c,
                &mut rng,
            )
            .expect("prefix line trick should succeed");

        m_i = *verifier
            .m
            .last()
            .expect("line trick should update the next layer claim");
        r_i = verifier
            .r
            .last()
            .cloned()
            .expect("line trick should update the next layer randomness");
    }

    PrefixState { m_i, r_i }
}

fn serialized_size<T: CanonicalSerialize>(value: &T) -> usize {
    value.serialized_size(Compress::No)
}

fn run_sumcheck_and_measure_bytes<P: GkrLayerProver<Fr>>(
    layer_prover: &mut P,
    claimed_sum: Fr,
) -> (FinalRound<Fr>, usize) {
    let mut verifier = SumCheckVerifier::new(
        layer_prover.num_rounds(),
        claimed_sum,
        layer_prover.degree_bounds(),
    );
    let mut rng = StdRng::seed_from_u64(CHALLENGE_SEED);
    let mut r_prev = Fr::zero();
    let mut total_bytes = 0usize;

    loop {
        let j = verifier.num_rounds_consumed();
        let g_j = layer_prover.round(r_prev, j);
        total_bytes += serialized_size(&g_j);

        match verifier
            .round(g_j, j, &mut rng)
            .expect("sum-check round should verify")
        {
            VerifierRoundResult::JthRound(r_j) => r_prev = r_j,
            VerifierRoundResult::FinalRound(final_round) => return (final_round, total_bytes),
        }
    }
}

fn measure_layer_bytes_baseline(case: &GkrCase, layer: usize) -> usize {
    let prefix = prepare_prefix_state(case, layer);
    let prover = GkrProver::new(case.circuit.clone(), case.input.clone());
    let mut layer_prover = prover.prove_layer(layer, prefix.r_i);
    let (final_round, round_bytes) = run_sumcheck_and_measure_bytes(&mut layer_prover, prefix.m_i);
    let claims = GkrLayerProver::finalize(&layer_prover, &final_round);
    let q = layer_prover.build_q(&claims.b_star, &claims.c_star);

    round_bytes + serialized_size(&q)
}

fn measure_protocol_bytes(case: &GkrCase, variant: ProtocolVariant) -> usize {
    let mut total_bytes = serialized_size(&top_claim(case));
    let mut rng = StdRng::seed_from_u64(CHALLENGE_SEED);
    let mut verifier = GkrVerifier::new(case.circuit.clone(), case.input.len());
    let mut m_i = top_claim(case);
    let mut r_i = Vec::new();

    match variant {
        ProtocolVariant::Baseline => {
            let prover = GkrProver::new(case.circuit.clone(), case.input.clone());

            for layer in 0..case.circuit.len() {
                let mut layer_prover = prover.prove_layer(layer, r_i.clone());
                let (final_round, round_bytes) =
                    run_sumcheck_and_measure_bytes(&mut layer_prover, m_i);
                let claims = GkrLayerProver::finalize(&layer_prover, &final_round);
                let q = layer_prover.build_q(&claims.b_star, &claims.c_star);
                total_bytes += round_bytes + serialized_size(&q);

                verifier
                    .line_trick(
                        q,
                        claims.b_star,
                        claims.c_star,
                        claims.w_b,
                        claims.w_c,
                        &mut rng,
                    )
                    .expect("line trick should succeed");

                m_i = *verifier.m.last().expect("line trick should update m_i");
                r_i = verifier
                    .r
                    .last()
                    .cloned()
                    .expect("line trick should update r_i");
            }
        }
        ProtocolVariant::Optimized => {
            let prover = OptimizedGkrProver::new(case.circuit.clone(), case.input.clone());

            for layer in 0..case.circuit.len() {
                let mut layer_prover = prover.prove_layer(layer, r_i.clone());
                let (final_round, round_bytes) =
                    run_sumcheck_and_measure_bytes(&mut layer_prover, m_i);
                let claims = GkrLayerProver::finalize(&layer_prover, &final_round);
                let q = layer_prover.build_q(&claims.b_star, &claims.c_star);
                total_bytes += round_bytes + serialized_size(&q);

                verifier
                    .line_trick(
                        q,
                        claims.b_star,
                        claims.c_star,
                        claims.w_b,
                        claims.w_c,
                        &mut rng,
                    )
                    .expect("line trick should succeed");

                m_i = *verifier.m.last().expect("line trick should update m_i");
                r_i = verifier
                    .r
                    .last()
                    .cloned()
                    .expect("line trick should update r_i");
            }
        }
    }

    total_bytes
}

fn prepare_baseline_layer_verification(
    case: &GkrCase,
    layer: usize,
) -> (LayerSumcheckProver<Fr>, LayerVerification<Fr>) {
    let prefix = prepare_prefix_state(case, layer);
    let prover = GkrProver::new(case.circuit.clone(), case.input.clone());
    let verifier = GkrVerifier::new(case.circuit.clone(), case.input.len());
    let mut rng = StdRng::seed_from_u64(CHALLENGE_SEED);
    let mut layer_prover = prover.prove_layer(layer, prefix.r_i.clone());
    let layer_check = verifier
        .verify_layer(layer, prefix.m_i, &prefix.r_i, &mut layer_prover, &mut rng)
        .expect("layer verification should succeed");

    (layer_prover, layer_check)
}

fn prepare_optimized_layer_verification(
    case: &GkrCase,
    layer: usize,
) -> (OptimizedLayerSumcheckProver<Fr>, LayerVerification<Fr>) {
    let prefix = prepare_prefix_state(case, layer);
    let prover = OptimizedGkrProver::new(case.circuit.clone(), case.input.clone());
    let verifier = GkrVerifier::new(case.circuit.clone(), case.input.len());
    let mut rng = StdRng::seed_from_u64(CHALLENGE_SEED);
    let mut layer_prover = prover.prove_layer(layer, prefix.r_i.clone());
    let layer_check = verifier
        .verify_layer(layer, prefix.m_i, &prefix.r_i, &mut layer_prover, &mut rng)
        .expect("layer verification should succeed");

    (layer_prover, layer_check)
}

// ── Full-protocol sweeps ────────────────────────────────────────────────────

fn bench_full_protocol_depth_scaling(c: &mut Criterion) {
    let fixed_width = 8;
    let circuit_seed = 123;
    let input_seed = 1;

    for (protocol_name, protocol_fn) in PROTOCOLS {
        let mut group = c.benchmark_group(format!("gkr/full_protocol/{protocol_name}/depth_sweep"));
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE);

        for &depth in SWEEP.depths {
            let case = make_case(depth, fixed_width, circuit_seed, input_seed);
            let total_bytes = match *protocol_name {
                "baseline" => measure_protocol_bytes(&case, ProtocolVariant::Baseline),
                "optimized" => measure_protocol_bytes(&case, ProtocolVariant::Optimized),
                _ => unreachable!(),
            };
            group.throughput(Throughput::Bytes(total_bytes as u64));

            let id = BenchmarkId::new(
                format!("w{fixed_width}_c{circuit_seed}_i{input_seed}_bytes{total_bytes}"),
                format!("d{depth}"),
            );
            group.bench_with_input(id, &case, |b, case| {
                b.iter_batched(
                    || {
                        (
                            case.circuit.clone(),
                            case.input.clone(),
                            StdRng::seed_from_u64(CHALLENGE_SEED),
                        )
                    },
                    |(circuit, input, mut rng)| {
                        protocol_fn(black_box(circuit), black_box(input), &mut rng)
                    },
                    BatchSize::SmallInput,
                );
            });
        }

        group.finish();
    }
}

fn bench_full_protocol_width_scaling(c: &mut Criterion) {
    let fixed_depth = 8;
    let circuit_seed = 123;
    let input_seed = 1;

    for (protocol_name, protocol_fn) in PROTOCOLS {
        let mut group = c.benchmark_group(format!("gkr/full_protocol/{protocol_name}/width_sweep"));
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE);

        for &max_width in SWEEP.max_widths {
            let case = make_case(fixed_depth, max_width, circuit_seed, input_seed);
            let total_bytes = match *protocol_name {
                "baseline" => measure_protocol_bytes(&case, ProtocolVariant::Baseline),
                "optimized" => measure_protocol_bytes(&case, ProtocolVariant::Optimized),
                _ => unreachable!(),
            };
            group.throughput(Throughput::Bytes(total_bytes as u64));

            let id = BenchmarkId::new(
                format!("d{fixed_depth}_c{circuit_seed}_i{input_seed}_bytes{total_bytes}"),
                format!("w{max_width}"),
            );
            group.bench_with_input(id, &case, |b, case| {
                b.iter_batched(
                    || {
                        (
                            case.circuit.clone(),
                            case.input.clone(),
                            StdRng::seed_from_u64(CHALLENGE_SEED),
                        )
                    },
                    |(circuit, input, mut rng)| {
                        protocol_fn(black_box(circuit), black_box(input), &mut rng)
                    },
                    BatchSize::SmallInput,
                );
            });
        }

        group.finish();
    }
}

fn bench_full_protocol_gates_and_width(c: &mut Criterion) {
    let input_seed = 1;
    let max_width = 10;
    let depth = 10;

    for (protocol_name, protocol_fn) in PROTOCOLS {
        let mut group = c.benchmark_group(format!("gkr/full_protocol/{protocol_name}/find_gates_and_width"));
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE);

        for &seed in SWEEP.gate_count_seeds {
            let case = make_case(depth, max_width, seed, input_seed);
            let gate_count = count_gates(case.circuit.clone());
            let layer_widths = find_all_widths(case.circuit.clone());

            group.throughput(Throughput::Elements(gate_count as u64));

            // Shortening for space friendly printing in terminal
            let widths_str = layer_widths.iter().map(|w| w.to_string()).collect::<Vec<_>>().join("-");


            let id = BenchmarkId::new(
                format!("c{seed}_i{input_seed}_d{depth}_mw{max_width}"),
                format!("widths[{widths_str}]_gates{gate_count}"),
            );
            group.bench_with_input(id, &case, |b, case| {
                b.iter_batched(
                    || {
                        (
                            case.circuit.clone(),
                            case.input.clone(),
                            StdRng::seed_from_u64(CHALLENGE_SEED),
                        )
                    },
                    |(circuit, input, mut rng)| {
                        protocol_fn(black_box(circuit), black_box(input), &mut rng)
                    },
                    BatchSize::SmallInput,
                );
            });
        }

        group.finish();
    }
}

fn bench_full_protocol_custom_shapes(c: &mut Criterion) {
    let input_seed = 1;

    for (protocol_name, protocol_fn) in PROTOCOLS {
        let mut group = c.benchmark_group(format!("gkr/full_protocol/{protocol_name}/custom_shapes"));
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE);

        for &(name, widths) in SWEEP.custom_circuits {
            let case = make_custom_case(widths, input_seed);
            let gate_count = count_gates(case.circuit.clone());
            let layer_widths = find_all_widths(case.circuit.clone());

            group.throughput(Throughput::Elements(gate_count as u64));

            let widths_str = layer_widths.iter().map(|w| w.to_string()).collect::<Vec<_>>().join("-");

            let id = BenchmarkId::new(
                format!("{name}_i{input_seed}"),
                format!("widths[{widths_str}]_gates{gate_count}"),
            );

            group.bench_with_input(id, &case, |b, case| {
                b.iter_batched(
                    || {
                        (
                            case.circuit.clone(),
                            case.input.clone(),
                            StdRng::seed_from_u64(CHALLENGE_SEED),
                        )
                    },
                    |(circuit, input, mut rng)| {
                        protocol_fn(black_box(circuit), black_box(input), &mut rng)
                    },
                    BatchSize::SmallInput,
                );
            });
        }

        group.finish();
    }
}

fn bench_seed_variance(c: &mut Criterion) {
    let depth = 8;
    let max_width = 8;

    let mut group = c.benchmark_group("gkr/full_protocol/seed_variance");
    group
        .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
        .sample_size(SAMPLE_SIZE);

    for &circuit_seed in SWEEP.circuit_seeds {
        for &input_seed in SWEEP.input_seeds {
            let case = make_case(depth, max_width, circuit_seed, input_seed);

            for (protocol_name, protocol_fn) in PROTOCOLS {
                let total_bytes = match *protocol_name {
                    "baseline" => measure_protocol_bytes(&case, ProtocolVariant::Baseline),
                    "optimized" => measure_protocol_bytes(&case, ProtocolVariant::Optimized),
                    _ => unreachable!(),
                };
                group.throughput(Throughput::Bytes(total_bytes as u64));

                let id = BenchmarkId::new(
                    format!("{protocol_name}_bytes{total_bytes}"),
                    format!("c{circuit_seed}_i{input_seed}"),
                );
                group.bench_with_input(id, &case, |b, case| {
                    b.iter_batched(
                        || {
                            (
                                case.circuit.clone(),
                                case.input.clone(),
                                StdRng::seed_from_u64(CHALLENGE_SEED),
                            )
                        },
                        |(circuit, input, mut rng)| {
                            protocol_fn(black_box(circuit), black_box(input), &mut rng)
                        },
                        BatchSize::SmallInput,
                    );
                });
            }
        }
    }

    group.finish();
}

// ── Prover and layer microbenchmarks ────────────────────────────────────────

fn bench_prover_new(c: &mut Criterion) {
    let fixed_depth = 8;
    let circuit_seed = 123;
    let input_seed = 1;

    for &max_width in SWEEP.max_widths {
        let case = make_case(fixed_depth, max_width, circuit_seed, input_seed);
        let mut group = c.benchmark_group(format!("gkr/prover/new/d{fixed_depth}_w{max_width}"));
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE);

        group.bench_function("baseline", |b| {
            b.iter_batched(
                || (case.circuit.clone(), case.input.clone()),
                |(circuit, input)| black_box(GkrProver::new(circuit, input)),
                BatchSize::SmallInput,
            );
        });

        group.bench_function("optimized", |b| {
            b.iter_batched(
                || (case.circuit.clone(), case.input.clone()),
                |(circuit, input)| black_box(OptimizedGkrProver::new(circuit, input)),
                BatchSize::SmallInput,
            );
        });

        group.finish();
    }
}

fn bench_prove_layer(c: &mut Criterion) {
    let case = make_case(8, 8, 123, 1);

    for layer in interesting_layers(case.depth) {
        let prefix = prepare_prefix_state(&case, layer);
        let layer_bytes = measure_layer_bytes_baseline(&case, layer);
        let mut group = c.benchmark_group(format!("gkr/prover/prove_layer/layer{layer}"));
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE)
            .throughput(Throughput::Bytes(layer_bytes as u64));

        group.bench_function(
            BenchmarkId::new(
                "baseline",
                format!("d{}_w{}_bytes{}", case.depth, case.max_width, layer_bytes),
            ),
            |b| {
                b.iter_batched(
                    || {
                        (
                            GkrProver::new(case.circuit.clone(), case.input.clone()),
                            prefix.r_i.clone(),
                        )
                    },
                    |(prover, r_i)| black_box(prover.prove_layer(layer, r_i)),
                    BatchSize::SmallInput,
                );
            },
        );

        group.bench_function(
            BenchmarkId::new(
                "optimized",
                format!("d{}_w{}_bytes{}", case.depth, case.max_width, layer_bytes),
            ),
            |b| {
                b.iter_batched(
                    || {
                        (
                            OptimizedGkrProver::new(case.circuit.clone(), case.input.clone()),
                            prefix.r_i.clone(),
                        )
                    },
                    |(prover, r_i)| black_box(prover.prove_layer(layer, r_i)),
                    BatchSize::SmallInput,
                );
            },
        );

        group.finish();
    }
}

fn bench_verify_layer(c: &mut Criterion) {
    let case = make_case(8, 8, 123, 1);

    for layer in interesting_layers(case.depth) {
        let prefix = prepare_prefix_state(&case, layer);
        let layer_bytes = measure_layer_bytes_baseline(&case, layer);
        let mut group = c.benchmark_group(format!("gkr/verifier/verify_layer/layer{layer}"));
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE)
            .throughput(Throughput::Bytes(layer_bytes as u64));

        group.bench_function(
            BenchmarkId::new(
                "baseline",
                format!("d{}_w{}_bytes{}", case.depth, case.max_width, layer_bytes),
            ),
            |b| {
                b.iter_batched(
                    || {
                        (
                            GkrVerifier::new(case.circuit.clone(), case.input.len()),
                            GkrProver::new(case.circuit.clone(), case.input.clone())
                                .prove_layer(layer, prefix.r_i.clone()),
                            StdRng::seed_from_u64(CHALLENGE_SEED),
                        )
                    },
                    |(verifier, mut layer_prover, mut rng)| {
                        black_box(
                            verifier
                                .verify_layer(
                                    layer,
                                    prefix.m_i,
                                    &prefix.r_i,
                                    &mut layer_prover,
                                    &mut rng,
                                )
                                .expect("baseline verify_layer should succeed"),
                        )
                    },
                    BatchSize::SmallInput,
                );
            },
        );

        group.bench_function(
            BenchmarkId::new(
                "optimized",
                format!("d{}_w{}_bytes{}", case.depth, case.max_width, layer_bytes),
            ),
            |b| {
                b.iter_batched(
                    || {
                        (
                            GkrVerifier::new(case.circuit.clone(), case.input.len()),
                            OptimizedGkrProver::new(case.circuit.clone(), case.input.clone())
                                .prove_layer(layer, prefix.r_i.clone()),
                            StdRng::seed_from_u64(CHALLENGE_SEED),
                        )
                    },
                    |(verifier, mut layer_prover, mut rng)| {
                        black_box(
                            verifier
                                .verify_layer(
                                    layer,
                                    prefix.m_i,
                                    &prefix.r_i,
                                    &mut layer_prover,
                                    &mut rng,
                                )
                                .expect("optimized verify_layer should succeed"),
                        )
                    },
                    BatchSize::SmallInput,
                );
            },
        );

        group.finish();
    }
}

fn bench_build_q(c: &mut Criterion) {
    let case = make_case(8, 8, 123, 1);

    for layer in interesting_layers(case.depth) {
        let baseline_bytes = measure_layer_bytes_baseline(&case, layer);
        let mut group = c.benchmark_group(format!("gkr/prover/build_q/layer{layer}"));
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE)
            .throughput(Throughput::Bytes(baseline_bytes as u64));

        group.bench_function(
            BenchmarkId::new(
                "baseline",
                format!(
                    "d{}_w{}_bytes{}",
                    case.depth, case.max_width, baseline_bytes
                ),
            ),
            |b| {
                b.iter_batched(
                    || prepare_baseline_layer_verification(&case, layer),
                    |(layer_prover, layer_check)| {
                        black_box(layer_prover.build_q(&layer_check.b_star, &layer_check.c_star))
                    },
                    BatchSize::SmallInput,
                );
            },
        );

        group.bench_function(
            BenchmarkId::new(
                "optimized",
                format!(
                    "d{}_w{}_bytes{}",
                    case.depth, case.max_width, baseline_bytes
                ),
            ),
            |b| {
                b.iter_batched(
                    || prepare_optimized_layer_verification(&case, layer),
                    |(layer_prover, layer_check)| {
                        black_box(layer_prover.build_q(&layer_check.b_star, &layer_check.c_star))
                    },
                    BatchSize::SmallInput,
                );
            },
        );

        group.finish();
    }
}

fn bench_line_trick(c: &mut Criterion) {
    let case = make_case(8, 8, 123, 1);

    for layer in interesting_layers(case.depth) {
        let layer_bytes = measure_layer_bytes_baseline(&case, layer);
        let mut group = c.benchmark_group(format!("gkr/verifier/line_trick/layer{layer}"));
        group
            .measurement_time(std::time::Duration::from_secs(TARGET_SECS))
            .sample_size(SAMPLE_SIZE)
            .throughput(Throughput::Bytes(layer_bytes as u64));

        group.bench_function(
            BenchmarkId::new(
                "baseline",
                format!("d{}_w{}_bytes{}", case.depth, case.max_width, layer_bytes),
            ),
            |b| {
                b.iter_batched(
                    || {
                        let (layer_prover, layer_check) =
                            prepare_baseline_layer_verification(&case, layer);
                        let q = layer_prover.build_q(&layer_check.b_star, &layer_check.c_star);
                        (
                            GkrVerifier::new(case.circuit.clone(), case.input.len()),
                            q,
                            layer_check,
                            StdRng::seed_from_u64(CHALLENGE_SEED),
                        )
                    },
                    |(mut verifier, q, layer_check, mut rng)| {
                        black_box(
                            verifier
                                .line_trick(
                                    q,
                                    layer_check.b_star,
                                    layer_check.c_star,
                                    layer_check.w_b,
                                    layer_check.w_c,
                                    &mut rng,
                                )
                                .expect("baseline line trick should succeed"),
                        )
                    },
                    BatchSize::SmallInput,
                );
            },
        );

        group.bench_function(
            BenchmarkId::new(
                "optimized",
                format!("d{}_w{}_bytes{}", case.depth, case.max_width, layer_bytes),
            ),
            |b| {
                b.iter_batched(
                    || {
                        let (layer_prover, layer_check) =
                            prepare_optimized_layer_verification(&case, layer);
                        let q = layer_prover.build_q(&layer_check.b_star, &layer_check.c_star);
                        (
                            GkrVerifier::new(case.circuit.clone(), case.input.len()),
                            q,
                            layer_check,
                            StdRng::seed_from_u64(CHALLENGE_SEED),
                        )
                    },
                    |(mut verifier, q, layer_check, mut rng)| {
                        black_box(
                            verifier
                                .line_trick(
                                    q,
                                    layer_check.b_star,
                                    layer_check.c_star,
                                    layer_check.w_b,
                                    layer_check.w_c,
                                    &mut rng,
                                )
                                .expect("optimized line trick should succeed"),
                        )
                    },
                    BatchSize::SmallInput,
                );
            },
        );

        group.finish();
    }
}




criterion_group!(
    benches,
    bench_full_protocol_custom_shapes,
    //bench_full_protocol_gates_and_width,
    /*bench_full_protocol_depth_scaling,
    bench_full_protocol_width_scaling,
    bench_seed_variance,
    bench_prover_new,
    bench_prove_layer,
    bench_verify_layer,
    bench_build_q,
    bench_line_trick,*/
);
criterion_main!(benches);
