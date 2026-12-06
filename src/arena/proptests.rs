use proptest::prelude::*;
use std::vec::Vec;

use super::{Arena, Direction, Down, Up};
use crate::buffer::Buffer;
use crate::heap::proptests::{VecOp, align, vec_ops, vecs_match_std, zeroed_blocks_are_zero};

/// Small enough that random calls regularly run out of room.
const CAPACITY: usize = 256;

fn vecs<Dir>(ops: Vec<VecOp>) -> Result<(), TestCaseError>
where
    Dir: Direction,
{
    let mut buffer = Buffer::<CAPACITY>::new();
    vecs_match_std(&Arena::<CAPACITY, Dir>::new(&mut buffer), ops)
}

fn zeroed<Dir>(size: usize, extra: usize, align: usize) -> Result<(), TestCaseError>
where
    Dir: Direction,
{
    let mut buffer = Buffer::<CAPACITY>::new();
    zeroed_blocks_are_zero(&Arena::<CAPACITY, Dir>::new(&mut buffer), size, extra, align)
}

proptest! {
    #[test]
    fn vecs_match_std_bumping_down(ops in vec_ops()) {
        vecs::<Down>(ops)?;
    }

    #[test]
    fn vecs_match_std_bumping_up(ops in vec_ops()) {
        vecs::<Up>(ops)?;
    }

    #[test]
    fn zeroed_blocks_are_zero_bumping_down(size in 0..=64usize, extra in 0..=64usize, align in align()) {
        zeroed::<Down>(size, extra, align)?;
    }

    #[test]
    fn zeroed_blocks_are_zero_bumping_up(size in 0..=64usize, extra in 0..=64usize, align in align()) {
        zeroed::<Up>(size, extra, align)?;
    }
}
