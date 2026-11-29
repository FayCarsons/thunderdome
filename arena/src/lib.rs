#![no_std]
// A normal build erases ghost code, leaving the values it reads unused.
#![cfg_attr(not(verus_keep_ghost), allow(dead_code, unused_variables))]
#![allow(private_bounds)]

#[cfg(test)]
extern crate std;

mod allocator;
mod arena;
mod direction;
mod layout;

pub use arena::{Arena, Buffer};
pub use direction::{Down, Up};
