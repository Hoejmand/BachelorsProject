use ark_ff::Field;
use ark_poly::DenseMultilinearExtension;
use ark_std::iterable::Iterable;
use rand::seq::SliceRandom;
use rand::Rng;
use std::cmp::PartialEq;

#[derive(Clone, Copy, PartialEq)]
pub enum Gatetype {
    Add,
    Mult,
}
#[derive(Clone, Copy)]
pub struct Gate {
    typ: Gatetype,
    left_in: usize,
    right_in: usize,
}
pub type Layer = Vec<Gate>;
pub type Circuit = Vec<Layer>; // Vec[Vec[Gate]]

// Circuit[i][j] -> Gate ´G´
// G = {typ, left_in, right_in}
// Circuit[i+1][G.left_in] -> The left input-gate for gate ´G´
// Circuit[i+1][G.right_in] -> The right input-gate for gate ´G´

pub type EvaluatedCircuit<F> = Vec<Vec<F>>;

impl Gate {
    /// Construtor for `Gate`
    ///
    /// having left_in (or right_in) = -1 means: no input
    pub fn new(typ: Gatetype, left_in: usize, right_in: usize) -> Gate {
        Self {
            typ,
            left_in,
            right_in,
        }
    }
    pub fn get_typ(&self) -> Gatetype {
        self.typ
    }
    pub fn get_left_in(&self) -> usize {
        self.left_in
    }
    pub fn get_right_in(&self) -> usize {
        self.right_in
    }
}

/// Creates a RANDOM circuit with each [`Layer`] having at most [`Width`] gates.
///
/// Each layer has to be fully connected to the one above, meaning each output,
/// has to become input to the layer below.
/// Output-Layer is at index 0
pub fn create_random_circuit<R: Rng>(depth: usize, max_width: usize, mut rng: R) -> Circuit {
    let mut circuit: Circuit = Vec::new();
    // Our GKR impl. has 1 output gate
    let mut current_width = 1;

    for i in 0..depth {
        let mut layer: Layer = Vec::new();

        let min_width_next = if i + 1 < depth {
            std::cmp::max(2, current_width / 2)
        } else {
            1
        };
        let max_width_next = std::cmp::min(current_width * 2, max_width);

        let width_next = rng.gen_range(min_width_next..=max_width_next);

        // Pool of input-gates
        // Ensures each gate below is connected to a gate above
        let mut pool_of_connections: Vec<usize> = (0..width_next).collect();

        while pool_of_connections.len() < 2 * current_width {
            pool_of_connections.push(rng.gen_range(0..width_next));
        }
        // Shuffle pool, to make it random
        pool_of_connections.shuffle(&mut rng);

        // Create gates and assign connections from the pool
        // This ensures that it's fully connected
        for j in 0..current_width {
            let typ = if rng.gen_bool(0.5) {
                Gatetype::Add
            } else {
                Gatetype::Mult
            };
            // Pick (0,1), then (2,3), etc.
            let left_in = pool_of_connections[2 * j];
            let right_in = pool_of_connections[2 * j + 1];

            layer.push(Gate::new(typ, left_in, right_in));
        }
        circuit.push(layer);
        current_width = width_next;
    }
    return circuit;
}

pub fn count_gates(circuit: Circuit) -> usize {
    let mut count = 0;
    for layer in circuit {
        count += layer.len();
    }
    count
}

pub fn find_max_width(circuit: Circuit) -> usize {
    let mut result = 0;
    for layer in circuit {
        if (result < layer.len()) {
            result = layer.len();
        }
    }
    result
}

pub fn find_all_widths(circuit: Circuit) -> Vec<usize> {
    let mut result = Vec::new();
    for layer in circuit {
        result.push(layer.len());
    }
    result
}
pub fn evaluate_circuit<F: Field>(circuit: &Circuit, input: Vec<F>) -> EvaluatedCircuit<F> {
    let mut evaluated_circuit: EvaluatedCircuit<F> = Vec::with_capacity(circuit.len());

    // current_input tracks the values flowing into the CURRENT layer we are evaluating
    let mut current_input = input;

    // Iterate through the circuit from bottom (layer d-1) up to top (layer 0)
    for layer in circuit.iter().rev() {
        // Create a temporary vector to hold the evaluations for this specific layer
        let mut evaluated_layer: Vec<F> = Vec::with_capacity(layer.len());

        // Iterate directly over the gates in this layer
        for gate in layer.iter() {
            let left_in = gate.get_left_in();
            let right_in = gate.get_right_in();

            let left_val = current_input[left_in];
            let right_val = current_input[right_in];

            // Evaluate the gate and push to our temporary layer
            match gate.get_typ() {
                Gatetype::Mult => evaluated_layer.push(left_val * right_val),
                Gatetype::Add => evaluated_layer.push(left_val + right_val),
            }
        }

        // The output of this layer becomes the input for the next layer up
        current_input = evaluated_layer.clone();

        evaluated_circuit.push(evaluated_layer);
    }

    // We built this from the bottom up, so evaluated_circuit[0] is the input-adjacent layer.
    // We reverse it so evaluated_circuit[0] becomes the final output layer, matching `Circuit`.
    evaluated_circuit.reverse();

    return evaluated_circuit;
}

/// Takes a vector as input, and changes it to a boolean mapping of its indexes, mapping to its values.
pub fn convert_to_boolean_mapping<F: Field>(evaluations: Vec<F>) -> impl Fn(&[u64]) -> F {
    // This closure will be returned
    move |bits: &[u64]| {
        // `compute_MLE` enumerates points in little-endian bit order, so we
        // must decode indices the same way here.
        let mut index = 0usize;
        for (i, bit) in bits.iter().enumerate() {
            index |= (*bit as usize) << i;
        }

        // Return the value at that index
        evaluations[index]
    }
}

// Add and mult functionality
pub fn add_i<F: Field>(
    circuit: &Circuit,
    layer: usize,
    gate_index: usize,
    b: usize,
    c: usize,
) -> F {
    let gate = &circuit[layer][gate_index];

    if (gate.typ == Gatetype::Add && gate.left_in == b && gate.right_in == c) {
        return F::one();
    } else {
        return F::zero();
    }
}
pub fn add_i_MLE<F: Field>(
    circuit: &Circuit,
    layer: usize,
    input_length: usize,
) -> DenseMultilinearExtension<F> {
    // Checks what n should be. If we are not in the last layer, we take the length of the layer below.
    //    Else we are at the last layer, and we make n equal to the input length instead.

    // We create some vector with a capacity equal to n^2 * length of circuit layer. Stores the evaluations.
    //    This represents all possible input pairs per gate, multiplied with the number of gates.

    // The triple for-loop iterates all gates in the outer loop, and uses the 2 inner loops to make all
    //    possible combinations of inputs to the different gates. The evaluation of the gate is then stored in evaluations.

    // The number of variables needed to represent all combinations is computed in num_vars.
    //    We then convert the indices of the evaluation vector for some boolean mapping to its values.
    //    If evaluations[3] -> 1, we get the mapping (0,1,1) -> 1, if num_vars == 3

    // *********************************************************************************************
    let n = if layer + 1 < circuit.len() {
        circuit[layer + 1].len()
    } else {
        input_length
    };

    let a_bits = circuit[layer].len().next_power_of_two().ilog2() as usize;
    let b_bits = n.next_power_of_two().ilog2() as usize;
    let c_bits = n.next_power_of_two().ilog2() as usize;

    let num_vars = a_bits + b_bits + c_bits;

    let num_combinations = 1 << num_vars; // 2^num_vars
    let mut evaluations = vec![F::zero(); num_combinations];

    for i in 0..circuit[layer].len() {
        for j in 0..n {
            for k in 0..n {
                let index = i + (j << a_bits) + (k << (a_bits + b_bits));
                evaluations[index] = add_i(&circuit, layer, i, j, k);
            }
        }
    }

    DenseMultilinearExtension::from_evaluations_vec(num_vars, evaluations)
}
pub fn mult_i<F: Field>(
    circuit: &Circuit,
    layer: usize,
    gate_index: usize,
    b: usize,
    c: usize,
) -> F {
    let gate = &circuit[layer][gate_index];

    if (gate.typ == Gatetype::Mult && gate.left_in == b && gate.right_in == c) {
        return F::one();
    } else {
        return F::zero();
    }
}
pub fn mult_i_MLE<F: Field>(
    circuit: &Circuit,
    layer: usize,
    input_length: usize,
) -> DenseMultilinearExtension<F> {
    // See add_i_MLE for documentation
    let n = if layer + 1 < circuit.len() {
        circuit[layer + 1].len()
    } else {
        input_length
    };

    let a_bits = circuit[layer].len().next_power_of_two().ilog2() as usize;
    let b_bits = n.next_power_of_two().ilog2() as usize;
    let c_bits = n.next_power_of_two().ilog2() as usize;

    let num_vars = a_bits + b_bits + c_bits;

    let num_combinations = 1 << num_vars; // 2^num_vars
    let mut evaluations = vec![F::zero(); num_combinations];

    for i in 0..circuit[layer].len() {
        for j in 0..n {
            for k in 0..n {
                let index = i + (j << a_bits) + (k << (a_bits + b_bits));
                evaluations[index] = mult_i(&circuit, layer, i, j, k);
            }
        }
    }

    DenseMultilinearExtension::from_evaluations_vec(num_vars, evaluations)
}
