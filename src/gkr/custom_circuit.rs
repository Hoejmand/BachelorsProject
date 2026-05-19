use rand::Rng;
use rand::seq::SliceRandom;

use crate::gkr::circuit::{Circuit, Gate, Gatetype, Layer};



/// Validates that a width sequence is legal:
/// - First layer (output) must be width 1
/// - Each consecutive pair must satisfy: next <= 2 * current (can't more than double toward input)
/// - Each layer must have width >= 1
pub fn validate_widths(widths: &[usize]) -> Result<(), String> {
    if widths.is_empty() {
        return Err("Width list is empty".to_string());
    }
    if widths[0] != 1 {
        return Err(format!("Output layer (index 0) must have width 1, got {}", widths[0]));
    }
    for i in 0..widths.len() - 1 {
        let current = widths[i];
        let next = widths[i + 1];
        if next == 0 {
            return Err(format!("Layer {} has width 0", i + 1));
        }
        // Going from layer i to layer i+1 (toward input):
        // The layer below (i+1) feeds into layer i.
        // Layer i needs 2*current_width input slots, and all next_width gates must be used.
        // So we need: next_width <= 2 * current_width  (can't have more inputs than slots)
        if next > 2 * current {
            return Err(format!(
                "Layer {}: width {} -> {} violates max-doubling rule (max allowed: {})",
                i, current, next, 2 * current
            ));
        }
    }
    Ok(())
}

/// Builds a circuit from an explicit width sequence using the same
/// pool-of-connections logic as `create_random_circuit`, ensuring:
/// - Every gate in layer i+1 is used as input at least once
/// - Every gate in layer i has exactly 2 inputs
///
/// `widths[0]` = output layer width (must be 1)
/// `widths[depth-1]` = input-adjacent layer width
pub fn create_custom_circuit<R: Rng>(
    widths: Vec<usize>,
    mut rng: R,
) -> Result<Circuit, String> {
    validate_widths(&widths)?;

    let mut circuit: Circuit = Vec::new();

    // current_width follows the SAME rule as random circuit
    let mut current_width = widths[0];

    for i in 0..widths.len() {
        let mut layer: Layer = Vec::new();

        // If this is the last layer, no need to enforce future connectivity
        let is_last = i == widths.len() - 1;

        let next_width = if !is_last {
            widths[i + 1]
        } else {
            1 // or arbitrary terminal value (unused structurally)
        };

        // pool ensures connectivity into next layer (same logic as random)
        let mut pool: Vec<usize> = (0..next_width).collect();

        while pool.len() < 2 * current_width {
            pool.push(rng.gen_range(0..next_width));
        }

        pool.shuffle(&mut rng);

        for j in 0..current_width {
            let typ = if rng.gen_bool(0.5) {
                Gatetype::Add
            } else {
                Gatetype::Mult
            };

            let left_in = pool[2 * j];
            let right_in = pool[2 * j + 1];

            layer.push(Gate::new(typ, left_in, right_in));
        }

        circuit.push(layer);

        // 🔥 THIS is the key alignment with random circuit
        if !is_last {
            current_width = widths[i + 1];
        }
    }

    Ok(circuit)
}

/// All benchmark circuits: depth 10, gate count 40, output width 1.
/// Gate count = sum of all widths except the implicit input layer.
/// Each shape tests a different width distribution hypothesis.
pub fn all_custom_widths() -> Vec<(&'static str, Vec<usize>)> {
    vec![
        // 1. FLAT — perfectly even, baseline
        // [1-4-4-4-4-5-5-5-4-4] = 40
        // No position bias, no concentration. Pure control case.
        ("flat", vec![1, 4, 4, 4, 4, 5, 5, 5, 4, 4]),

        // 2. BELL — peaks in the middle, tapers both ends
        // [1-2-4-6-8-8-6-4-2-1] = 42, adjust to [1-2-4-6-7-8-6-4-2-1] = 41
        // use [1-2-4-6-7-7-6-4-2-1] = 40 ✓
        // Large layers are centered — our hypothesis says this should be fast.
        ("bell", vec![1, 2, 4, 6, 7, 7, 6, 4, 2, 1]),

        // 3. RAMP UP — monotonically grows toward input
        // [1-2-3-4-4-5-5-5-5-6] = 40 ✓
        // Largest layers at input end — hypothesis predicts slow.
        ("ramp_up", vec![1, 2, 3, 4, 4, 5, 5, 5, 5, 6]),

        // 4. RAMP DOWN — monotonically shrinks toward input (mirror of ramp up)
        // [1-6-5-5-5-5-4-4-3-2] = 40 ✓
        // Largest layers near output — hypothesis predicts fast.
        ("ramp_down", vec![1, 6, 5, 5, 5, 5, 4, 4, 3, 2]),

        // 5. LATE SPIKE — mass concentrated at input end
        // [1-2-2-3-3-4-4-5-7-9] = 40 ✓
        // Check: 1->2 ✓, 2->2 ✓, 2->3 ✓, 3->3 ✓, 3->4 ✓, 4->4 ✓, 4->5 ✓, 5->7 ✓, 7->9 ✓ (9 <= 14)
        // Extreme back-loading — hypothesis predicts this is the slowest.
        ("late_spike", vec![1, 2, 2, 3, 3, 4, 4, 5, 7, 9]),

        // 6. EARLY SPIKE — mirror: mass near output
        // [1-9-7-5-4-4-3-3-2-2] = 40 ✓
        // Check: 1->9 violates! 9 > 2*1=2. Must fix.
        // Max we can have at layer 1 is 2. So early spike is heavily constrained by output=1.
        // Best we can do: [1-2-4-8-7-6-4-3-3-2] = 40 ✓
        // Check: 1->2 ✓, 2->4 ✓, 4->8 ✓, 8->7 ✓, 7->6 ✓, 6->4 ✓, 4->3 ✓, 3->3 ✓, 3->2 ✓
        // Peak is at layer 3 (early-ish), then tapers toward input.
        ("early_spike", vec![1, 2, 4, 8, 7, 6, 4, 3, 3, 2]),

        // 7. SAWTOOTH — alternating narrow/wide
        // [1-2-4-2-4-2-4-2-4-2] = 27, too few. Scale up:
        // [1-2-4-2-6-2-6-2-6-2] = 33, still short.
        // [1-2-4-3-6-3-6-3-6-3] = 37
        // [1-2-4-3-6-3-6-4-6-5] = 40 ✓
        // Check: 1->2 ✓, 2->4 ✓, 4->3 ✓, 3->6 ✓(6<=6), 6->3 ✓, 3->6 ✓, 6->4 ✓, 4->6 ✓, 6->5 ✓
        // Tests whether oscillating width is better/worse than smooth shapes.
        ("sawtooth", vec![1, 2, 4, 3, 6, 3, 6, 4, 6, 5]),

        // 8. FRONT HEAVY — two big layers right after output, then thin
        // Constrained by output=1: layer1 max=2, layer2 max=4, layer3 max=8
        // [1-2-4-8-6-4-4-4-4-3] = 40 ✓
        // Check: 1->2 ✓, 2->4 ✓, 4->8 ✓, 8->6 ✓, 6->4 ✓, 4->4 ✓, 4->4 ✓, 4->4 ✓, 4->3 ✓
        // As front-heavy as the doubling constraint allows — should be fast per hypothesis.
        ("front_heavy", vec![1, 2, 4, 8, 6, 4, 4, 4, 4, 3]),

        // 9. BACK HEAVY — thin near output, two big layers near input
        // [1-2-2-3-3-3-4-6-8-8] = 40 ✓
        // Check: 1->2 ✓, 2->2 ✓, 2->3 ✓, 3->3 ✓, 3->3 ✓, 3->4 ✓, 4->6 ✓, 6->8 ✓, 8->8 ✓
        // Direct controlled contrast to front_heavy — same total, opposite placement.
        ("back_heavy", vec![1, 2, 2, 3, 3, 3, 4, 6, 8, 8]),
    ]
}
