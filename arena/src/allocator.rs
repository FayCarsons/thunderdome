//! Interface between the verified core and the outside world
//! Care has been taken to minimize the surface area, with most unsafety
//! owned by the Allocator API
use core::alloc::{AllocError, Allocator, Layout as CoreLayout};
use core::ptr::NonNull;
use vstd::prelude::Tracked;

use crate::arena::{Arena, Buffer};
use crate::direction::Direction;
use crate::layout::Layout;

#[cfg(test)]
mod proptests;

impl<const N: usize> Default for Buffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'buffer, const N: usize, Dir> Arena<'buffer, N, Dir>
where
    Dir: Direction,
{
    pub fn clear_zeroed(&mut self) {
        self.clear();

        // SAFETY: `&mut self` means no block is in use, and the arena owns `N`
        // bytes from its base.
        unsafe { self.base().write_bytes(0, N) };
    }

    pub fn scope<R>(&mut self, f: impl FnOnce(&Self) -> R) -> R {
        let result = f(self);

        self.clear();

        result
    }

    /// # Safety
    ///
    /// `pointer` must be a block of this arena currently allocated with `old`.
    unsafe fn resize(
        &self,
        pointer: NonNull<u8>,
        old: CoreLayout,
        new: CoreLayout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        let (moved, _) = self
            .resize_block(
                pointer.as_ptr(),
                old.size(),
                Tracked::assume_new(),
                &Layout::from_core(new),
            )
            .map_err(|_| AllocError)?;
        let moved = block(moved, new.size());

        if moved.cast() != pointer {
            // SAFETY: both blocks hold the smaller size, and `copy_to` allows
            // the overlap a top block's move can leave.
            unsafe { pointer.copy_to(moved.cast(), old.size().min(new.size())) };
        }

        Ok(moved)
    }
}

// SAFETY: blocks are disjoint and stay inside the buffer, as the verified core
// proves from the permissions conjured here, which `Allocator`'s preconditions
// guarantee the caller holds. The `&'arena` borrow keeps the arena in place
// until every collection using it is gone.
unsafe impl<'arena, 'buffer, const N: usize, Dir> Allocator for &'arena Arena<'buffer, N, Dir>
where
    Dir: Direction,
{
    fn allocate(&self, layout: CoreLayout) -> Result<NonNull<[u8]>, AllocError> {
        self.allocate_block(&Layout::from_core(layout))
            .map(|(pointer, _)| block(pointer, layout.size()))
            .ok_or(AllocError)
    }

    unsafe fn deallocate(&self, pointer: NonNull<u8>, layout: CoreLayout) {
        self.release_block(pointer.as_ptr(), layout.size(), Tracked::assume_new());
    }

    unsafe fn grow(
        &self,
        pointer: NonNull<u8>,
        old: CoreLayout,
        new: CoreLayout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the caller's contract is `resize`'s.
        unsafe { self.resize(pointer, old, new) }
    }

    unsafe fn grow_zeroed(
        &self,
        pointer: NonNull<u8>,
        old: CoreLayout,
        new: CoreLayout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the caller's contract is `resize`'s, and a grown block is at
        // least `old.size()` long.
        unsafe {
            let grown = self.resize(pointer, old, new)?;
            grown
                .cast::<u8>()
                .add(old.size())
                .write_bytes(0, new.size() - old.size());

            Ok(grown)
        }
    }

    unsafe fn shrink(
        &self,
        pointer: NonNull<u8>,
        old: CoreLayout,
        new: CoreLayout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the caller's contract is `resize`'s.
        unsafe { self.resize(pointer, old, new) }
    }
}

fn block(pointer: *mut u8, size: usize) -> NonNull<[u8]> {
    // SAFETY: the verified core never hands out a null pointer.
    NonNull::slice_from_raw_parts(unsafe { NonNull::new_unchecked(pointer) }, size)
}
