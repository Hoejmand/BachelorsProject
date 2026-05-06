use ark_ff::Field;
use ark_poly::{univariate, DenseMultilinearExtension, Polynomial};
use ark_std::fmt::Debug;

use crate::gkr::circuit::{add_i_MLE, evaluate_circuit, mult_i_MLE, Circuit, EvaluatedCircuit};
use crate::gkr::prover::{GkrLayerProver, LayerClaims};
use crate::sum_check::boolean_hypercube::BooleanHypercube;
use crate::sum_check::verifier::FinalRound;

pub struct OptimizedProver<F: Field + Debug> {
    pub circuit: Circuit,
    pub evaluated_circuit: EvaluatedCircuit<F>,
    pub input: Vec<F>,
}

pub struct OptimizedLayerSumcheckProver<F: Field + Debug> {
    add_vals: Vec<F>,
    mult_vals: Vec<F>,
    w_b_vals: Vec<F>,
    w_c_vals: Vec<F>,
    c_1: F,
    w_i_plus_1: DenseMultilinearExtension<F>,
    k_i_plus_1: usize,
}

impl<F: Field + Debug> OptimizedProver<F> {
    pub fn new(circuit: Circuit, input: Vec<F>) -> Self {
        let evaluated_circuit = evaluate_circuit(&circuit, input.clone());
        Self {
            circuit,
            evaluated_circuit,
            input,
        }
    }

    pub fn prove_layer(&self, i: usize, r_i: Vec<F>) -> OptimizedLayerSumcheckProver<F> {
        let next_layer_vals = if i + 1 < self.evaluated_circuit.len() {
            &self.evaluated_circuit[i + 1]
        } else {
            &self.input
        };

        let k_i_plus_1 = next_layer_vals.len().next_power_of_two().ilog2() as usize;
        let mut padded_vals = next_layer_vals.clone();
        padded_vals.resize(1usize << k_i_plus_1, F::zero());
        let w_i_plus_1 = DenseMultilinearExtension::from_evaluations_vec(k_i_plus_1, padded_vals);

        let add_i = add_i_MLE(&self.circuit, i, self.input.len());
        let mult_i = mult_i_MLE(&self.circuit, i, self.input.len());
        let num_rounds = k_i_plus_1 * 2;

        let mut add_vals = Vec::with_capacity(1usize << num_rounds);
        let mut mult_vals = Vec::with_capacity(1usize << num_rounds);
        let mut w_b_vals = Vec::with_capacity(1usize << num_rounds);
        let mut w_c_vals = Vec::with_capacity(1usize << num_rounds);
        let mut c_1 = F::zero();

        for bc in BooleanHypercube::<F>::new(num_rounds as u32) {
            let b = &bc[..k_i_plus_1];
            let c = &bc[k_i_plus_1..];

            let mut r_b_c = r_i.clone();
            r_b_c.extend_from_slice(b);
            r_b_c.extend_from_slice(c);

            let add_val = add_i.evaluate(&r_b_c);
            let mult_val = mult_i.evaluate(&r_b_c);
            let w_b = w_i_plus_1.evaluate(&b.to_vec());
            let w_c = w_i_plus_1.evaluate(&c.to_vec());

            add_vals.push(add_val);
            mult_vals.push(mult_val);
            w_b_vals.push(w_b);
            w_c_vals.push(w_c);

            c_1 += add_val * (w_b + w_c) + mult_val * w_b * w_c;
        }

        OptimizedLayerSumcheckProver {
            add_vals,
            mult_vals,
            w_b_vals,
            w_c_vals,
            c_1,
            w_i_plus_1,
            k_i_plus_1,
        }
    }
}

impl<F: Field + Debug> OptimizedLayerSumcheckProver<F> {
    pub fn claimed_sum(&self) -> F {
        self.c_1
    }

    pub fn num_rounds(&self) -> usize {
        self.k_i_plus_1 * 2
    }

    pub fn degree_bounds(&self) -> Vec<usize> {
        vec![2; self.num_rounds()]
    }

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

    fn fold(vals: &[F], r: F) -> Vec<F> {
        vals.chunks(2)
            .map(|chunk| (F::one() - r) * chunk[0] + r * chunk[1])
            .collect()
    }

    fn extrapolate(pair_0: F, pair_1: F) -> F {
        -pair_0 + F::from(2u64) * pair_1
    }
}

impl<F: Field + Debug> GkrLayerProver<F> for OptimizedLayerSumcheckProver<F> {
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
        if j != 0 {
            self.add_vals = Self::fold(&self.add_vals, r_prev);
            self.mult_vals = Self::fold(&self.mult_vals, r_prev);
            self.w_b_vals = Self::fold(&self.w_b_vals, r_prev);
            self.w_c_vals = Self::fold(&self.w_c_vals, r_prev);
        }

        let mut g0 = F::zero();
        let mut g1 = F::zero();
        let mut g2 = F::zero();

        for i in (0..self.add_vals.len()).step_by(2) {
            let add0 = self.add_vals[i];
            let add1 = self.add_vals[i + 1];
            let mult0 = self.mult_vals[i];
            let mult1 = self.mult_vals[i + 1];
            let w_b0 = self.w_b_vals[i];
            let w_b1 = self.w_b_vals[i + 1];
            let w_c0 = self.w_c_vals[i];
            let w_c1 = self.w_c_vals[i + 1];

            let add2 = Self::extrapolate(add0, add1);
            let mult2 = Self::extrapolate(mult0, mult1);
            let w_b2 = Self::extrapolate(w_b0, w_b1);
            let w_c2 = Self::extrapolate(w_c0, w_c1);

            g0 += add0 * (w_b0 + w_c0) + mult0 * w_b0 * w_c0;
            g1 += add1 * (w_b1 + w_c1) + mult1 * w_b1 * w_c1;
            g2 += add2 * (w_b2 + w_c2) + mult2 * w_b2 * w_c2;
        }

        interpolate_deg2([g0, g1, g2])
    }

    fn finalize(&self, final_round: &FinalRound<F>) -> LayerClaims<F> {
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

fn interpolate_deg2<F: Field>(evals: [F; 3]) -> univariate::SparsePolynomial<F> {
    let samples = [
        (F::zero(), evals[0]),
        (F::one(), evals[1]),
        (F::from(2u64), evals[2]),
    ];

    interpolate_univariate(&samples)
}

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

fn multiply_by_linear<F: Field>(coefficients: &[F], constant_term: F, linear_term: F) -> Vec<F> {
    let mut product = vec![F::zero(); coefficients.len() + 1];

    for (degree, coefficient) in coefficients.iter().enumerate() {
        product[degree] += *coefficient * constant_term;
        product[degree + 1] += *coefficient * linear_term;
    }

    product
}
