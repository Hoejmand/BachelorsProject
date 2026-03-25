use ark_std::rand::Rng;
use crate::circuit::Circuit;

mod circuit;
#[cfg(test)]
mod tests;
mod verifier;
mod prover;
mod variate_polynomial;

fn main() {
    println!("Hello, world!");
}


pub fn run_gkr_protocol<R: Rng> (circuit: &Circuit, rng: &mut R)  {

}