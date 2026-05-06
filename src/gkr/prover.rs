use ark_ff::Field;
use ark_poly::{univariate, DenseMultilinearExtension, Polynomial};
use ark_std::fmt::Debug;

use crate::gkr::circuit::{add_i_MLE, evaluate_circuit, mult_i_MLE, Circuit, EvaluatedCircuit};
use crate::sum_check::boolean_hypercube::BooleanHypercube;
use crate::sum_check::verifier::FinalRound;
use crate::sum_check::{prover::Prover as SumCheckProver, SumCheckPoly};

/// GKR Prover
///
/// Contains the [`circuit`], the input vector [`input`],
/// and an evaluated circuit [`evaluate_circuit`]
pub struct Prover<F: Field + Debug> {
    pub circuit: Circuit,
    pub evaluated_circuit: EvaluatedCircuit<F>,
    pub input: Vec<F>,
}

/// Wrapper around the generic [`SumCheckProver`] for one GKR layer
///
/// In each layer we need a [`SumCheckProver`], so we can utilize the sum-check implementation
/// The Layer-Prover also knows the extension of W{i+1} ([`w_i_plus_1`])
/// and the given input length k_i+1 for layer below ([`k_i_plus_1`]).
pub struct LayerSumcheckProver<F: Field + Debug> {
    sumcheck_prover: SumCheckProver<F, LayerPoly<F>>,
    w_i_plus_1: DenseMultilinearExtension<F>,
    k_i_plus_1: usize,
}

/// Stores the final claims from one GKR layer
///
/// Used for: keeping the two final sumcheck points [`b_star`] and [`c_star`], together
/// with the claimed values `w_b = W_{i+1}(b_star)` and `w_c = W_{i+1}(c_star)`.
pub struct LayerClaims<F: Field> {
    pub b_star: Vec<F>,
    pub c_star: Vec<F>,
    pub w_b: F,
    pub w_c: F,
}

pub trait GkrLayerProver<F: Field> {
    fn claimed_sum(&self) -> F;
    fn num_rounds(&self) -> usize;
    fn degree_bounds(&self) -> Vec<usize>;
    fn round(&mut self, r_prev: F, j: usize) -> univariate::SparsePolynomial<F>;
    fn finalize(&self, final_round: &FinalRound<F>) -> LayerClaims<F>;
}

impl<F: Field + Debug> Prover<F> {
    pub fn new(circuit: Circuit, input: Vec<F>) -> Self {
        let evaluated_circuit = evaluate_circuit(&circuit, input.clone());
        Self {
            circuit,
            evaluated_circuit,
            input,
        }
    }

    /// Build the GKR layer polynomial and hand it to the sumcheck prover
    ///
    /// Used for: building the layer polynomial for layer [`i`] and wrapping it in a
    /// [`LayerSumcheckProver`], so the sumcheck protocol can be run on that layer
    pub fn prove_layer(&self, i: usize, r_i: Vec<F>) -> LayerSumcheckProver<F> {
        let next_layer_vals = if i + 1 < self.evaluated_circuit.len() {
            &self.evaluated_circuit[i + 1]
        } else {
            &self.input
        };

        let k_i_plus_1 = next_layer_vals.len().next_power_of_two().ilog2() as usize;
        let mut padded_vals = next_layer_vals.clone();
        padded_vals.resize(1usize << k_i_plus_1, F::zero());
        let w_i_plus_1 = DenseMultilinearExtension::from_evaluations_vec(k_i_plus_1, padded_vals);

        let layer_poly = LayerPoly {
            r_i,
            add_i: add_i_MLE(&self.circuit, i, self.input.len()),
            mult_i: mult_i_MLE(&self.circuit, i, self.input.len()),
            w_i_plus_1: w_i_plus_1.clone(),
            k_i_plus_1,
        };

        LayerSumcheckProver {
            sumcheck_prover: SumCheckProver::new(layer_poly),
            w_i_plus_1,
            k_i_plus_1,
        }
    }
}

impl<F: Field + Debug> LayerSumcheckProver<F> {
    pub fn claimed_sum(&self) -> F {
        self.sumcheck_prover.c_1()
    }

    pub fn num_rounds(&self) -> usize {
        self.k_i_plus_1 * 2
    }

    /// Used for: giving the verifier the degree bound for each sumcheck round.
    pub fn degree_bounds(&self) -> Vec<usize> {
        vec![2; self.num_rounds()]
    }

    pub fn round(&mut self, r_prev: F, j: usize) -> univariate::SparsePolynomial<F> {
        self.sumcheck_prover.round(r_prev, j)
    }

    /// Builds the univariate polynomial q(t) = W_{i+1}(ω(t)) where l is the line
    /// connecting b* and c*.
    ///
    /// Used for: Creating the prover’s line-restriction polynomial in the GKR protocol.
    ///
    /// Intuition:
    /// This reduces the next-layer multilinear extension W_{i+1} to a single variable
    /// by restricting it to the line l(t) = b* + t(c* - b*), enabling efficient
    /// verification using a low-degree univariate polynomial.
    ///
    /// Since W_{i+1} is multilinear in k variables, q has degree at most k.
    pub fn build_q(&self, b_star: &[F], c_star: &[F]) -> univariate::SparsePolynomial<F> {
        let k = self.k_i_plus_1;
        assert_eq!(b_star.len(), k, "b* must match the next-layer arity");
        assert_eq!(c_star.len(), k, "c* must match the next-layer arity");

        let eval = |t: F| {
            let point: Vec<F> = b_star
                .iter()
                .zip(c_star.iter())
                .map(|(b, c)| *b + t * (*c - *b))
                .collect();

            self.w_i_plus_1.evaluate(&point)
        };

        let samples: Vec<(F, F)> = (0..=k)
            .map(|t| {
                let t = F::from(t as u64);
                (t, eval(t))
            })
            .collect();

        interpolate_univariate(&samples)
    }

    /// Used for:
    /// turning the final sumcheck point into the GKR claims [`b_star`], [`c_star`],
    /// [`w_b`], and [`w_c`].
    pub fn finalize(&self, final_round: &FinalRound<F>) -> LayerClaims<F> {
        let b_star = final_round.random_point[..self.k_i_plus_1].to_vec();
        let c_star = final_round.random_point[self.k_i_plus_1..].to_vec();
        let w_b = self.w_i_plus_1.evaluate(&b_star);
        let w_c = self.w_i_plus_1.evaluate(&c_star);

        LayerClaims {
            b_star,
            c_star,
            w_b,
            w_c,
        }
    }
}

impl<F: Field + Debug> GkrLayerProver<F> for LayerSumcheckProver<F> {
    fn claimed_sum(&self) -> F {
        self.claimed_sum()
    }

    fn num_rounds(&self) -> usize {
        self.num_rounds()
    }

    fn degree_bounds(&self) -> Vec<usize> {
        self.degree_bounds()
    }

    fn round(&mut self, r_prev: F, j: usize) -> univariate::SparsePolynomial<F> {
        self.round(r_prev, j)
    }

    fn finalize(&self, final_round: &FinalRound<F>) -> LayerClaims<F> {
        self.finalize(final_round)
    }
}

#[derive(Clone)]
pub struct LayerPoly<F: Field + Debug> {
    pub r_i: Vec<F>,
    pub add_i: DenseMultilinearExtension<F>,
    pub mult_i: DenseMultilinearExtension<F>,
    pub w_i_plus_1: DenseMultilinearExtension<F>,
    pub k_i_plus_1: usize,
}

impl<F: Field + Debug> SumCheckPoly<F> for LayerPoly<F> {
    fn num_vars(&self) -> usize {
        self.k_i_plus_1 * 2
    }

    fn evaluate(&self, bc: &[F]) -> F {
        let b = &bc[0..self.k_i_plus_1];
        let c = &bc[self.k_i_plus_1..];

        let mut r_b_c = self.r_i.clone();
        r_b_c.extend_from_slice(b);
        r_b_c.extend_from_slice(c);

        let add_i_val = self.add_i.evaluate(&r_b_c);
        let mult_i_val = self.mult_i.evaluate(&r_b_c);
        let w_i_plus_1_b = self.w_i_plus_1.evaluate(&b.to_vec());
        let w_i_plus_1_c = self.w_i_plus_1.evaluate(&c.to_vec());

        (add_i_val * (w_i_plus_1_b + w_i_plus_1_c)) + (mult_i_val * (w_i_plus_1_b * w_i_plus_1_c))
    }

    /// Similar to the multi_to_uni function.
    ///
    /// Difference is that in GKR we know the round polynomial can have degree 2,
    /// so evaluating only at 0 and 1 is not enough. Instead, we evaluate at
    /// `t = 0, 1, 2`, sum over all remaining boolean assignments, and then
    /// interpolate (using the helper [`interpolate_deg2`]) the unique degree-2
    /// polynomial from those three values.
    fn to_univariate_in_round_j(&self, j: usize, r: &[F]) -> univariate::SparsePolynomial<F> {
        let num_free = self.num_vars() - j - 1;
        let mut evals = [F::zero(), F::zero(), F::zero()];

        for x_point in BooleanHypercube::<F>::new(num_free as u32) {
            for (t_idx, t_val) in [F::zero(), F::one(), F::from(2u64)].into_iter().enumerate() {
                let mut point = r.to_vec();
                point.push(t_val);
                point.extend(x_point.iter().copied());
                evals[t_idx] += self.evaluate(&point);
            }
        }

        interpolate_deg2(evals)
    }

    /// Returns the degree bound for one variable in the GKR layer polynomial.
    /// This is always 2
    /// Why:
    /// `add_i` and `mult_i` are multilinear, so each variable has degree at most `1`
    /// `W(b)` and `W(c)` are also multilinear
    ///
    /// In the products
    ///   `add_i(r_i,b,c) * (W(b) + W(c))`
    /// and
    ///   `mult_i(r_i,b,c) * W(b) * W(c)`,
    /// a single variable can therefore appear with degree at most `2`.
    /// So every round polynomial in this GKR sumcheck has degree at most `2`.
    /// Used in sum_check/mod.rs for degree bounds
    fn degree_in_var(&self, _var: usize) -> usize {
        2
    }
}

/// Interpolates a univariate polynomial from its values at distinct points.
///
/// Used for: reconstructing the exact line restriction q(t) = W_{i+1}(b* + t(c* - b*)).
fn interpolate_univariate<F: Field>(samples: &[(F, F)]) -> univariate::SparsePolynomial<F> {
    let mut result = vec![F::zero(); samples.len()];

    for (i, (x_i, y_i)) in samples.iter().enumerate() {
        let mut basis = vec![F::one()];
        let mut denominator = F::one();

        for (j, (x_j, _)) in samples.iter().enumerate() {
            if i == j {
                continue;
            }

            basis = multiply_by_linear(&basis, -*x_j, F::one());
            denominator *= *x_i - *x_j;
        }

        let scale = *y_i
            * denominator
                .inverse()
                .expect("sample points must be distinct");
        for (degree, coeff) in basis.into_iter().enumerate() {
            result[degree] += coeff * scale;
        }
    }

    let coefficients = result
        .into_iter()
        .enumerate()
        .filter_map(|(degree, coeff)| (!coeff.is_zero()).then_some((degree, coeff)))
        .collect();

    univariate::SparsePolynomial::from_coefficients_vec(coefficients)
}

/// Interpolates a degree-2 polynomial from its values at `t = 0, 1, 2`.
fn interpolate_deg2<F: Field>(evals: [F; 3]) -> univariate::SparsePolynomial<F> {
    let samples = [
        (F::zero(), evals[0]),
        (F::one(), evals[1]),
        (F::from(2u64), evals[2]),
    ];

    interpolate_univariate(&samples)
}

fn multiply_by_linear<F: Field>(coefficients: &[F], constant_term: F, linear_term: F) -> Vec<F> {
    let mut product = vec![F::zero(); coefficients.len() + 1];

    for (degree, coefficient) in coefficients.iter().enumerate() {
        product[degree] += *coefficient * constant_term;
        product[degree + 1] += *coefficient * linear_term;
    }

    product
}
