use ark_ff::Field;
use crate::gkr::circuit::{evaluate_circuit, Gate, Gatetype, Layer, EvaluatedCircuit, Circuit};
use crate::sum_check::{
    prover::Prover as SumCheckProver,
    verifier::{Verifier as SumCheckVerifier, VerifierRoundResult},
};


pub struct Prover<F:Field> {
    circuit: Circuit,
    evaluated_circuit: EvaluatedCircuit<F>,
    input: Vec<F>,
}

impl <F:Field> Prover<F> {
    pub fn new(circuit: Circuit, input: Vec<F>) -> Self {
        let eval_c = evaluate_circuit(&circuit, input.clone());
        Self {
            circuit,
            evaluated_circuit : eval_c.clone(),
            input : input.clone(),
        }
    }

    pub fn round(&mut self) {
        todo!()
    }
}