use core::alloc::Layout;
use std::string::ToString;
use proptest::prelude::*;

mod vecs;
mod zeroed;

/// Small enough that random calls regularly run out of room.
const CAPACITY: usize = 256;

/// Up to the buffer's own alignment, so no block needs padding.
fn align() -> impl Strategy<Value = usize> {
    (0..=4u32).prop_map(|shift| 1 << shift)
}

fn layout(size: usize, align: usize) -> Result<Layout, TestCaseError> {
    Layout::from_size_align(size, align).map_err(|error| TestCaseError::fail(error.to_string()))
}
