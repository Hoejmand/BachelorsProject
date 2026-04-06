

# Test and benchmarking needs:

- Circuit testing (*randomness*)
- Maybe more unit-testing
- 
- 

- Benchmark our sum_check implementation
- 

# Understanding needs:

- Ending of gkr/prover. Something about the degree check. **ChatGPT said it was needed** 
- How to use the Func parameter in compute_MLE. Specifically in gkr/mod::run_gkr_protocol where I need to create an extension of the input vector. Is it just boolean mapping as well?
- 

# Implementation needs:

- gkr/mod
  - in here we need to create the final method
  - connecting all the helpers and run the GKR completely



```rust
pub fn run_gkr_protocol<F: Field, R: Rng> (circuit: Circuit, input: Vec<F>, rng: &mut R) -> Result<(), Box<dyn std::error::Error>>  {
let mut gkr_prover: Prover<F> = prover::Prover::new(circuit, input.clone());
let mut gkr_verifier: Verifier<F> = verifier::Verifier::new(circuit, input.len());

    // Prover sends D
    // Verifier picks r_0
    // The remainder of the protocol is devoted to confirming that
    // ----> m_0 = W_0(r_0)
    // (It's the MLE of W_0! - but I can't make tilde sign)*

    let mut m_i: Vec<F> = gkr_prover.evaluated_circuit[0].clone();
    let mut r_i: Vec<F> = Vec::new();


    // For loop from i in [0, 1, ..., d-1]
    // In each round define the 2k_i+1 variante polynomial
    // and sumcheck the claim sum is equal to m_i
    // Do the line trick, so we don't expand the forward check to double for each round
    for i in 0..circuit.len() {
        let mut layer_prover : LayerSumcheckProver<F> = gkr_prover.prove_layer(i, r_i.clone());
        assert_eq!(layer_prover.claimed_sum(), m_i.iter().sum(), "The claimed sum of layer {i} doesn't match");

        let layer_check: LayerVerification<F> = gkr_verifier.verify_layer(i, m_i.iter().sum(), &r_i, &mut layer_prover, rng)?;
        let q = layer_check.something();
        gkr_verifier.line_trick(q, layer_check.b_star, layer_check.c_star, layer_check.w_b, layer_check.w_c, rng);

        m_i = q.evaluate(r_star);
        r_i = gkr_verifier.r[i].clone();
    }

    // Verifier checks directly m_d = W_d(r_d)
    // W_d is simply the MLE of the input
    let input_mle = compute_MLE(convert_to_boolean_mapping, input);
    assert_eq!(input_mle.evaluate(&r_i), m_i, "Final check didn't succeed");
    todo!()

}
```