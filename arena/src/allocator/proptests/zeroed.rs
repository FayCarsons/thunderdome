use super::{CAPACITY, align, layout};
use crate::arena::{Arena, Buffer};
use crate::direction::{Direction, Down, Up};
use core::alloc::Allocator;
use proptest::prelude::*;

const DIRT: u8 = 0xa5;

fn all(block: &[u8], value: u8) -> bool {
    block.iter().all(|&byte| byte == value)
}

/// Zeroing happens outside the verified core, over bytes earlier blocks left
/// behind.
fn zeroed_blocks_are_zero<Dir>(size: usize, extra: usize, align: usize) -> Result<(), TestCaseError>
where
    Dir: Direction,
{
    let mut buffer = Buffer::<CAPACITY>::new();
    let arena = Arena::<CAPACITY, Dir>::new(&mut buffer);
    let allocator = &arena;
    let old = layout(size, align)?;
    let new = layout(size + extra, align)?;

    let dirty = allocator
        .allocate(new)
        .map_err(|_| TestCaseError::reject("too big"))?;
    unsafe {
        dirty.cast::<u8>().write_bytes(DIRT, new.size());
        allocator.deallocate(dirty.cast(), new);
    }

    let block = allocator
        .allocate_zeroed(old)
        .map_err(|_| TestCaseError::fail("refused a block that fit"))?;
    prop_assert!(
        all(unsafe { block.as_ref() }, 0),
        "allocate_zeroed left dirt"
    );

    unsafe { block.cast::<u8>().write_bytes(DIRT, old.size()) };
    let grown = unsafe { allocator.grow_zeroed(block.cast(), old, new) }
        .map_err(|_| TestCaseError::fail("refused a grow that fit"))?;
    let grown = unsafe { grown.as_ref() };
    prop_assert!(
        all(&grown[..old.size()], DIRT),
        "grow_zeroed lost the old contents"
    );
    prop_assert!(all(&grown[old.size()..], 0), "grow_zeroed left dirt");

    Ok(())
}

proptest! {
    #[test]
    fn zeroed_blocks_are_zero_bumping_down(size in 0..=64usize, extra in 0..=64usize, align in align()) {
        zeroed_blocks_are_zero::<Down>(size, extra, align)?;
    }

    #[test]
    fn zeroed_blocks_are_zero_bumping_up(size in 0..=64usize, extra in 0..=64usize, align in align()) {
        zeroed_blocks_are_zero::<Up>(size, extra, align)?;
    }
}
