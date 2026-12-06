use core::mem::MaybeUninit;
use vstd::prelude::*;
use vstd::raw_ptr::PointsToRaw;

verus! {
    #[repr(align(16))]
    pub struct Buffer<const N: usize>([MaybeUninit<u8>; N]);

    impl<const N: usize> Buffer<N> {
        pub const fn new() -> Self {
            Self([MaybeUninit::uninit(); N])
        }

        // Trusted: `&mut self` grants these `N` bytes alone, and no Rust object
        // wraps the address space.
        #[verifier::external_body]
        pub(crate) fn claim(&mut self) -> ((base, memory): (*mut u8, Tracked<PointsToRaw>))
            ensures
                memory@.is_range(base@.addr as int, N as int),
                memory@.provenance() == base@.provenance,
                base@.addr != 0,
                base@.addr + N <= usize::MAX,
        {
            (self.0.as_mut_ptr().cast(), Tracked::assume_new())
        }
    }
} // verus!

impl<const N: usize> Default for Buffer<N> {
    fn default() -> Self {
        Self::new()
    }
}
