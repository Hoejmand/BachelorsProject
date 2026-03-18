use std::marker::PhantomData;
use ark_ff::{Field, Zero};
use bitvec::prelude::*;

/// STRUCT FOR HYPERCUBE
pub struct BooleanHypercube<F: Field> {
    v: u32,
    current: u64,
    _field: PhantomData<F>,
}

/// CONSTRUCTOR FOR HYPERCUBE
impl<F: Field> BooleanHypercube<F> {
    pub fn new(n: u32) -> Self {
        Self {
            v: n,
            current: 0,
            _field: PhantomData,
        }
    }

}

/// ITERATE THROUGH A HYPERCUBE
impl<F: Field> Iterator for BooleanHypercube<F> {
    type Item = Vec<F>;

    fn next(&mut self) -> Option<Self::Item> {
        // Check if you have reached the last bit
        if self.current == 2u64.pow(self.v) {
            return None;
        } else {
            // Make u64 to a vector for each byte (8 long)
            let vec = self.current.to_le_bytes();

            // Takes the vector, and turns it into bits (true or false)
            // 'unwrap()' because try_from_slice can fail
            let slice: &BitSlice<u8> = BitSlice::try_from_slice(&vec).unwrap();
            self.current += 1;

            // Map the values from Booleans to 0 and 1.
            // Return the final vector, the next number represented as a bit-string (vector of 0 and 1).
            return Some(slice.iter().take(self.v as usize)
                            .map(|f| match *f {
                                false => F::zero(),
                                true  => F::one(), })
                            .collect(),
            );
        }
    }
}
