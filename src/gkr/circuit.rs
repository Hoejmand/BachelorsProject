use ark_ff::{Field};

pub enum Gatetype {Add, Mult}
pub struct Gate {typ: Gatetype, left_in: usize, right_in: usize}
type Layer = Vec<Gate>;
type Circuit = Vec<Layer>; // Vec[Vec[Gate]]

// Circuit[i][j] -> Gate ´G´
// G = {typ, left_in, right_in}
// Circuit[i+1][G.left_in] -> The left input-gate for gate ´G´
// Circuit[i+1][G.right_in] -> The right input-gate for gate ´G´

type EvaluatedCircuit = Vec<Vec<F:Field>>;



