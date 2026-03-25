use ark_std::rand::Rng;

mod circuit;
use crate::circuit::Circuit;
#[cfg(test)]
mod tests;
fn main() {
    println!("Hello, world!");
}
pub fn run_gkr_protocol<R: Rng> (circuit: &Circuit, rng: &mut R)  {

}