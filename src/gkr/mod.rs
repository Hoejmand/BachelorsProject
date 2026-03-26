use rand::Rng;
use crate::gkr::circuit::Circuit;

pub mod circuit;
pub mod verifier;
pub mod prover;
pub mod variate_polynomial;

#[cfg(test)]
mod tests;

pub fn run_gkr_protocol<R: Rng> (circuit: &Circuit, rng: &mut R)  {

}