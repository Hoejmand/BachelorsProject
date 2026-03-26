use ark_ff::Field;
use ark_poly::{univariate, DenseMultilinearExtension, Polynomial};
use ark_std::rand::Rng;
use crate::gkr::circuit::Circuit;
use crate::gkr::prover::Prover;
use crate::sum_check::{
    prover::Prover as SumCheckProver,
    verifier::{Verifier as SumCheckVerifier, VerifierRoundResult},
};

pub struct Verifier<F: Field> {
    circuit: Circuit,
    m: Vec<F>,
    r: Vec<Vec<F>>,
    state: VerifierState<F>,
}

enum VerifierState<F: Field> {
    Empty,
    RunningSumCheck {
        /// b and c.
        bc: Vec<F>,
        // verifier: sum_check/verifier type
        add_i: DenseMultilinearExtension<F>,
        mul_i: DenseMultilinearExtension<F>,
    },
}


impl<F: Field> Verifier<F> {
    pub fn new(circuit: Circuit) -> Self {
        Self{ circuit, m: vec![], r: vec![], state: VerifierState::Empty, }
    }

    pub fn verify_layer<R: Rng>(&mut self, prover: &mut Prover<F>, mut rng: R) {
        // TODO
    }

    /// The Line Trick
    /// v_b = Claimed W_{i+1}(b*)
    /// v_c = Claimed W_{i+1}(c*)
    pub fn line_trick<R:Rng>(&mut self, q: univariate::SparsePolynomial<F>, b_star: F, c_star: F, v_b: F, v_c: F, rng: &mut R) -> Result<(), ()> {
        if q.evaluate(&F::zero()) != v_b || q.evaluate(&F::one()) != v_c {
            return Err(());
        }
        let r_star = F::rand(rng);
        // TODO
        Ok(())
    }

    pub fn verify_inputs(&self, actual_inputs: Vec<F>) -> bool {
        // TODO
        true
    }

}

