use std::marker::PhantomData;
use ark_ff::Field;
use ark_poly::univariate;
use crate::sum_check::boolean_hypercube::BooleanHypercube;
use crate::sum_check::SumCheckPoly;

pub struct OptimizedProver<F: Field, P: SumCheckPoly<F>> {
    pub p: P,
    pub q: P,
    p_vals: Vec<F>,
    q_vals: Vec<F>,
    c_1: F,
    r: Vec<F>,
    _phantom: PhantomData<P>,
}

impl<F: Field, P:SumCheckPoly<F>> OptimizedProver<F, P> {
    /// Create a new [`OptimizedProver`] where the polynomial g = p * q.
    pub fn new(p: P, q: P) -> Self {
        let num_vars = p.num_vars(); // Correct num_vars?

        let mut p_vals = Vec::with_capacity(1 << num_vars);
        let mut q_vals = Vec::with_capacity(1 << num_vars);

        let mut c_1 = F::zero();

        for point in BooleanHypercube::<F>::new(num_vars as u32) {
            let p_value = p.evaluate(&point);
            let q_value = q.evaluate(&point);

            p_vals.push(p_value);
            q_vals.push(q_value);

            c_1 += p_value * q_value;
        }

        println!("c_1 = {:?}", c_1);
        println!("p_vals = {:?}", p_vals);
        println!("q_vals = {:?}", q_vals);

        // Manually verify: sum of p*q over hypercube
        let manual: F = p_vals.iter().zip(q_vals.iter()).map(|(a,b)| *a * *b).sum();
        println!("manual sum = {:?}, matches c_1: {}", manual, manual == c_1);

        Self {
            p,
            q,
            p_vals,
            q_vals,
            c_1,
            r: Vec::with_capacity(num_vars),
            _phantom: PhantomData,
        }


    }

    pub fn fold(vals: &[F], r: F) -> Vec<F> {
        vals
            // Turns the array into pairs of two [[0,1], [2,3]... etc
            .chunks(2)

            // This applies the interpolation to each pair
            // (1-r) * p(r_1,...,0,...,x_n) + r * p(r_1,...,1,...,x_n)
            .map(|c| (F::one() - r) * c[0] + r * c[1])
            .collect()
    }

    /// Get the value C_1 that prover claims equal true answer.
    pub fn c_1(&self) -> F {
        self.c_1
    }

    /// Round function for the [`OptimizedProver`]
    ///
    /// Add the previous challenge to the r vector and then
    /// make the multivariate polynomial a univariate with fixed vars
    pub fn round(&mut self, r_j: F, j: usize) -> univariate::SparsePolynomial<F> {

        // STEP 1: fold using previous challenge
        if j != 0 {
            self.p_vals = Self::fold(&self.p_vals, r_j);
            self.q_vals = Self::fold(&self.q_vals, r_j);
            self.r.push(r_j);
        }
        println!("Step 1 of round {} is OK", j);

        // STEP 2: compute g(0), g(1), g(2) since we have a 2-degree poly by p * q
        let mut g0 = F::zero();
        let mut g1 = F::zero();
        let mut g2 = F::zero();

        for i in (0..self.p_vals.len()).step_by(2) {
            let p0 = self.p_vals[i];
            let p1 = self.p_vals[i + 1];
            let q0 = self.q_vals[i];
            let q1 = self.q_vals[i + 1];

            // Evaluate at x_j = 0 and x_j = 1 directly from stored values
            g0 += p0 * q0;
            g1 += p1 * q1;

            // Evaluate at x_j = 2 by linear extension of p and q individually:
            // p(2) = (1-2)*p(0) + 2*p(1) = -p(0) + 2*p(1)
            // q(2) = (1-2)*q(0) + 2*q(1) = -q(0) + 2*q(1)
            // We extrapolate using linearity of p and q
            let two = F::from(2u64);
            let p2 = -p0 + two * p1;
            let q2 = -q0 + two * q1;
            g2 += p2 * q2;
        }

        // STEP 3: interpolate degree-2 polynomial through (0,g0), (1,g1), (2,g2)
        // We just solve the system, and aqquire g(j):
        //   g(0) = c0                        => c0 = g0
        //   g(1) = c0 + c1 + c2              => c1 = g1 - g0 - c2
        //   g(2) = c0 + 2*c1 + 4*c2          => c2 = (g0 - 2*g1 + g2) / 2

        let two = F::from(2u64);
        let two_inv = two.inverse().expect("2 is invertible");

        let c0 = g0;
        let c2 = (g0 - two * g1 + g2) * two_inv;
        let c1 = g1 - g0 - c2;

        let coeffs = vec![(0, c0), (1, c1), (2, c2)];

        univariate::SparsePolynomial::from_coefficients_vec(coeffs)
    }
}
