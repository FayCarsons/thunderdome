//! Harnesses for the unverified glue in `heap`, generic over the allocator so
//! each one instantiates them against its own heap.
use core::alloc::Layout;
use proptest::prelude::*;
use std::string::ToString;

mod vecs;
mod zeroed;

pub(crate) use vecs::{VecOp, vec_ops, vecs_match_std};
pub(crate) use zeroed::zeroed_blocks_are_zero;

/// Up to `Buffer`'s own alignment, so no block needs padding.
pub(crate) fn align() -> impl Strategy<Value = usize> {
    (0..=4u32).prop_map(|shift| 1 << shift)
}

fn layout(size: usize, align: usize) -> Result<Layout, TestCaseError> {
    Layout::from_size_align(size, align).map_err(|error| TestCaseError::fail(error.to_string()))
}
