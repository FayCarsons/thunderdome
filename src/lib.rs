#![no_std]
// A normal build erases ghost code, leaving the values it reads unused.
#![cfg_attr(not(verus_keep_ghost), allow(dead_code, unused_variables))]
#![allow(private_bounds)]

#[cfg(test)]
extern crate std;

pub mod arena;
mod buffer;
mod heap;
mod layout;
mod span;

pub use buffer::Buffer;
