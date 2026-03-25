use std::collections::{HashSet, LinkedList};
use ark_ff::{Field};
use rand::Rng;

#[derive(Clone, Copy)]
pub enum Gatetype {Add, Mult}
pub struct Gate {typ: Gatetype, left_in: usize, right_in: usize}
type Layer = Vec<Gate>;
type Circuit = Vec<Layer>; // Vec[Vec[Gate]]

// Circuit[i][j] -> Gate ´G´
// G = {typ, left_in, right_in}
// Circuit[i+1][G.left_in] -> The left input-gate for gate ´G´
// Circuit[i+1][G.right_in] -> The right input-gate for gate ´G´

type EvaluatedCircuit = Vec<Vec<F>>;


impl Gate {
    /// Construtor for `Gate`
    /// having left_in (or right_in) = -1 means:
    /// no input
    pub fn new(typ: Gatetype, left_in: usize, right_in: usize) -> Gate {
        Self{typ, left_in, right_in}
    }

    pub fn get_typ(&self) -> Gatetype { self.typ }
    pub fn get_left_in(&self) -> usize { self.left_in }
    pub fn get_right_in(&self) -> usize { self.right_in }

}


impl Layer {
    pub fn add(&mut self, gate: Gate) {
        self.push(gate);
    }
}

/// Creates a random circuit with each `Layer` having at most `Width` gates.
/// Each layer has to be fully connected to the one above, meaning each output,
/// has to become input to the layer below.
/// Output-Layer is at index 0
pub fn create_random_circuit<R: Rng>(depth: usize, max_width: usize, rng: R) -> Circuit {
    let mut circuit: Circuit = Vec::new();
    // Our GKR impl. has 1 output gate
    let mut current_width = 1;

    for i in (0..depth) {
        let mut layer: Layer = Vec::new();

        let min_width_next = std::cmp::max(1, current_width / 2);
        let max_width_next = std::cmp::min(current_width * 2, max_width);

        let width_next = rng.gen_range(min_width_next, max_width_next);

        // Pool of input-gates
        // Ensures each gate below is connected to a gate above
        let mut pool_of_connections: Vec<usize> = (0.. width_next).collect();

        while pool_of_connections.len() < 2 * current_width {
            pool_of_connections.push(rng.gen_range(0, width_next));
        }
        // Shuffle pool, to make it random
        pool_of_connections.shuffle(rng);


        // Create gates and assign connections from the pool
        // This ensures that it's fully connected
        for _j in 0..current_width {
            let typ = if rng.gen_bool(0.5) { Gatetype::Add } else { Gatetype::Mult};
            // Pick (0,1), then (2,3), etc.
            let left_in = pool_of_connections[2*j];
            let right_in = pool_of_connections[2*j+1];

            layer.push(Gate::new(typ, left_in, right_in));
        }
        circuit.push(layer);
    }
    return circuit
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

    evaluated_circuit
}