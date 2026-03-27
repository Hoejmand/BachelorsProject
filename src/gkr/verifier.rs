use ark_ff::Field;
use ark_poly::{multivariate, univariate, DenseMultilinearExtension, Polynomial};
use ark_std::iterable::Iterable;
use ark_std::rand::Rng;
use crate::gkr::circuit::{add_i_MLE, mult_i_MLE, Circuit};
use crate::gkr::prover::Prover;
use crate::sum_check::{prover::Prover as SumCheckProver, run_sumcheck_protocol, verifier::{Verifier as SumCheckVerifier, VerifierRoundResult}};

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
        b_c: Vec<F>,
        verifier: SumCheckVerifier<F>,
        add_i: DenseMultilinearExtension<F>,
        mult_i: DenseMultilinearExtension<F>,
    },
}


impl<F: Field + Iterable> Verifier<F> {
    pub fn new(circuit: Circuit) -> Self {
        Self{ circuit: circuit, m: vec![], r: vec![], state: VerifierState::Empty, }
    }

    pub fn verify_layer<R: Rng>(&mut self, prover: &mut Prover<F>, rng: &mut R) -> Result<(), ()> {
        // 1. Setup phase: Transition state to RunningSumCheck, generate add_i/mul_i
        // 2. Loop sumcheck rounds with the prover
        // 3. Finalize sumcheck and check against add_i and mul_i
        // 4. Call line_trick to prepare z_{i+1} and v_{i+1}

        //let mut sumcheck_verifier = SumCheckVerifier::new(self.m.len(), self.m.last(), ???);

        let add_i: DenseMultilinearExtension<F> = add_i_MLE(&vec![], 0, prover.input.len());
        //let mult_i: DenseMultilinearExtension<F> = mult_i_MLE(&vec![], 0, prover.input.len());


        //self.state = VerifierState::RunningSumCheck { // bc: Vec::new(),
           // verifier: *null(), //sumcheck_verifier,
           // add_i,
           // mult_i,
        //};


        for i in 0..self.circuit.len() {
            //run_sumcheck_protocol_gkr(num_vars=???, SumCheckProver::new(Default::default()), sumcheck_verifier, rng)
        }

        if !self.verify_inputs(vec![]) {
            return Err(());
        }

        //if self.line_trick((), (), (), (), (), rng) != Ok(()) {
            return Err(());
        // }

        Ok(())
    }

    /// The Line Trick
    /// w_b = Claimed W_{i+1}(b*)
    /// w_c = Claimed W_{i+1}(c*)
    pub fn line_trick<R: Rng>(
        &mut self,
        q: univariate::SparsePolynomial<F>,
        b_star: Vec<F>,
        c_star: Vec<F>,
        w_b: F,
        w_c: F,
        rng: &mut R,
    ) -> Result<(), ()>
    {
        if q.evaluate(&F::zero()) != w_b || q.evaluate(&F::one()) != w_c {
            return Err(());
        }
        let r_star = F::rand(rng);

        self.m.push(q.evaluate(&r_star));

        // Update the random point for the next layer: r_{i+1} = l(r*)
        // Step 3.4 in protocol
        // The line l(t) can be represented as the following:
        // l(t) = b_star + t · (c_star - b_star)
        //       => l(0) = b_star,   l(1) = c_star
        // Source: https://blog.chainsafe.io/understanding-gkr/
        let r_i_plus_1: Vec<F> = b_star.iter().zip(c_star.iter())
            .map(|(b, c)| *b + r_star * (*c - *b))  // l(r*) component-wise
            .collect();
        self.r.push(r_i_plus_1);

        Ok(())
    }

    pub fn verify_inputs(&self, actual_inputs: Vec<F>) -> bool {
        // TODO
        true
    }

}

