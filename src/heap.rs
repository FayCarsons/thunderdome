//! An allocator's verified core implements `Heap`, then `allocator!` connects
//! it to `core::alloc::Allocator`. That connection is the only unverified code
//! an allocator needs, and it is shared by all of them.
use core::alloc::{AllocError, Layout as CoreLayout};
use core::ptr::NonNull;
use vstd::prelude::*;
use vstd::raw_ptr::PointsToRaw;

use crate::layout::Layout;

#[cfg(test)]
pub(crate) mod proptests;

verus! {
    pub(crate) open spec fn is_aligned_nonnull(pointer: *mut u8, layout: &Layout) -> bool {
        &&& pointer@.addr != 0
        &&& layout.aligns(pointer@.addr as int)
    }

    pub(crate) trait Heap: Sized {
        spec fn is_block(&self, pointer: *mut u8, size: usize, block: PointsToRaw) -> bool;

        fn allocate_block(&self, layout: &Layout) -> (allocated: Option<(*mut u8, Tracked<PointsToRaw>)>)
            ensures allocated matches Some((pointer, block)) ==> self.is_block(pointer, layout.size(), block@) && is_aligned_nonnull(pointer, layout);

        fn release_block(&self, pointer: *mut u8, size: usize, block: Tracked<PointsToRaw>)
            requires self.is_block(pointer, size, block@);

        fn resize_block(&self, pointer: *mut u8, old_size: usize, block: Tracked<PointsToRaw>, layout: &Layout)
            -> (resized: Result<(*mut u8, Tracked<PointsToRaw>), Tracked<PointsToRaw>>)
            requires self.is_block(pointer, old_size, block@),
            ensures resized matches Ok((pointer, block)) ==> self.is_block(pointer, layout.size(), block@) && is_aligned_nonnull(pointer, layout);
    }
} // verus!

macro_rules! allocator {
    ([$($generics:tt)*] $heap:ty) => {
        // SAFETY: blocks are disjoint, aligned and inside the heap, as its
        // verified core proves from the permissions `heap` conjures, which
        // `Allocator`'s preconditions guarantee the caller holds.
        unsafe impl<$($generics)*> core::alloc::Allocator for $heap {
            fn allocate(
                &self,
                layout: core::alloc::Layout,
            ) -> Result<core::ptr::NonNull<[u8]>, core::alloc::AllocError> {
                $crate::heap::allocate(self, layout)
            }

            unsafe fn deallocate(&self, pointer: core::ptr::NonNull<u8>, layout: core::alloc::Layout) {
                // SAFETY: the caller's contract is `deallocate`'s.
                unsafe { $crate::heap::deallocate(self, pointer, layout) }
            }

            unsafe fn grow(
                &self,
                pointer: core::ptr::NonNull<u8>,
                old: core::alloc::Layout,
                new: core::alloc::Layout,
            ) -> Result<core::ptr::NonNull<[u8]>, core::alloc::AllocError> {
                // SAFETY: the caller's contract is `resize`'s.
                unsafe { $crate::heap::resize(self, pointer, old, new) }
            }

            unsafe fn grow_zeroed(
                &self,
                pointer: core::ptr::NonNull<u8>,
                old: core::alloc::Layout,
                new: core::alloc::Layout,
            ) -> Result<core::ptr::NonNull<[u8]>, core::alloc::AllocError> {
                // SAFETY: the caller's contract is `grow_zeroed`'s.
                unsafe { $crate::heap::grow_zeroed(self, pointer, old, new) }
            }

            unsafe fn shrink(
                &self,
                pointer: core::ptr::NonNull<u8>,
                old: core::alloc::Layout,
                new: core::alloc::Layout,
            ) -> Result<core::ptr::NonNull<[u8]>, core::alloc::AllocError> {
                // SAFETY: the caller's contract is `resize`'s.
                unsafe { $crate::heap::resize(self, pointer, old, new) }
            }
        }
    };
}

pub(crate) use allocator;

pub(crate) fn allocate<H>(heap: &H, layout: CoreLayout) -> Result<NonNull<[u8]>, AllocError>
where
    H: Heap,
{
    heap.allocate_block(&Layout::from_core(layout))
        .map(|(pointer, _)| block(pointer, layout.size()))
        .ok_or(AllocError)
}

/// # Safety
///
/// `pointer` must be a block of `heap` currently allocated with `layout`.
pub(crate) unsafe fn deallocate<H>(heap: &H, pointer: NonNull<u8>, layout: CoreLayout)
where
    H: Heap,
{
    heap.release_block(pointer.as_ptr(), layout.size(), Tracked::assume_new());
}

/// # Safety
///
/// `pointer` must be a block of `heap` currently allocated with `old`.
pub(crate) unsafe fn resize<H>(
    heap: &H,
    pointer: NonNull<u8>,
    old: CoreLayout,
    new: CoreLayout,
) -> Result<NonNull<[u8]>, AllocError>
where
    H: Heap,
{
    let (moved, _) = heap
        .resize_block(
            pointer.as_ptr(),
            old.size(),
            Tracked::assume_new(),
            &Layout::from_core(new),
        )
        .map_err(|_| AllocError)?;
    let moved = block(moved, new.size());

    if moved.cast() != pointer {
        // SAFETY: both blocks hold the smaller size, and `copy_to` allows them
        // to overlap.
        unsafe { pointer.copy_to(moved.cast(), old.size().min(new.size())) };
    }

    Ok(moved)
}

/// # Safety
///
/// `resize`'s, and `new` is at least as large as `old`.
pub(crate) unsafe fn grow_zeroed<H>(
    heap: &H,
    pointer: NonNull<u8>,
    old: CoreLayout,
    new: CoreLayout,
) -> Result<NonNull<[u8]>, AllocError>
where
    H: Heap,
{
    // SAFETY: the caller's contract is `resize`'s, and a grown block is at
    // least `old.size()` long.
    unsafe {
        let grown = resize(heap, pointer, old, new)?;
        grown
            .cast::<u8>()
            .add(old.size())
            .write_bytes(0, new.size() - old.size());

        Ok(grown)
    }
}

fn block(pointer: *mut u8, size: usize) -> NonNull<[u8]> {
    // SAFETY: a verified core never hands out a null pointer.
    NonNull::slice_from_raw_parts(unsafe { NonNull::new_unchecked(pointer) }, size)
}
