#[cfg(verus_keep_ghost)]
use vstd::arithmetic::div_mod::{lemma_mod_add_multiples_vanish, lemma_small_mod, lemma_sub_mod_noop};
use vstd::prelude::*;

verus! {
    #[allow(unreachable_pub)]
    #[verifier::external_type_specification]
    #[verifier::external_body]
    pub struct ExtLayout(core::alloc::Layout);

    pub(crate) struct Layout {
        size: usize,
        align: usize,
    }

    proof fn lemma_aligned_apart(low: int, high: int, align: int)
        requires
            0 < align,
            low % align == 0,
            high % align == 0,
            low < high,
        ensures low + align <= high,
    {
        lemma_sub_mod_noop(high, low, align);
        lemma_small_mod(0, align as nat);
        if high - low < align {
            lemma_small_mod((high - low) as nat, align as nat);
        }
    }

    impl Layout {
        #[verifier::type_invariant]
        spec fn power_of_two(self) -> bool {
            0 < self.align && self.align & ((self.align - 1) as usize) == 0
        }

        pub(crate) closed spec fn spec_size(&self) -> usize {
            self.size
        }

        pub(crate) closed spec fn spec_align(&self) -> usize {
            self.align
        }

        pub(crate) open spec fn aligns(self, address: int) -> bool {
            address % (self.align() as int) == 0
        }

        // Trusted: `core::alloc::Layout` guarantees a nonzero power-of-two alignment.
        #[verifier::external_body]
        pub(crate) fn from_core(layout: core::alloc::Layout) -> Self {
            Self { size: layout.size(), align: layout.align() }
        }

        #[verifier::when_used_as_spec(spec_size)]
        pub(crate) fn size(&self) -> (size: usize)
            ensures size == self.size(),
            opens_invariants none
            no_unwind
        {
            self.size
        }

        #[verifier::when_used_as_spec(spec_align)]
        pub(crate) fn align(&self) -> (align: usize)
            ensures
                align == self.align(),
                0 < align,
            opens_invariants none
            no_unwind
        {
            proof { use_type_invariant(self); }

            self.align
        }

        pub(crate) fn round_down(&self, address: usize) -> (rounded: usize)
            ensures
                self.aligns(rounded as int),
                rounded <= address < rounded + self.align(),
                forall|aligned: int| #[trigger] self.aligns(aligned) && aligned <= address ==> aligned <= rounded,
            opens_invariants none
            no_unwind
        {
            proof { use_type_invariant(self); }

            let align = self.align;
            let rounded = address & !(align - 1);

            proof {
                assert(rounded % align == 0) by (bit_vector)
                    requires
                        0 < align,
                        align & ((align - 1) as usize) == 0,
                        rounded == address & !((align - 1) as usize);
                assert(rounded <= address < rounded + align) by (bit_vector)
                    requires
                        0 < align,
                        align & ((align - 1) as usize) == 0,
                        rounded == address & !((align - 1) as usize);
                assert forall|aligned: int| #[trigger] self.aligns(aligned) && aligned <= address implies aligned <= rounded by {
                    if rounded < aligned {
                        lemma_aligned_apart(rounded as int, aligned, align as int);
                    }
                }
            }

            rounded
        }

        pub(crate) fn padding(&self, address: usize) -> (padding: usize)
            ensures
                self.aligns(address + padding),
                padding < self.align(),
                forall|aligned: int| #[trigger] self.aligns(aligned) && address <= aligned ==> address + padding <= aligned,
            opens_invariants none
            no_unwind
        {
            proof { use_type_invariant(self); }

            let align = self.align;
            let rounded = self.round_down(address);
            let excess = address - rounded;
            let padding = (align - excess) & (align - 1);

            proof {
                assert(padding == if excess == 0 { 0 } else { (align - excess) as usize }) by (bit_vector)
                    requires
                        align & ((align - 1) as usize) == 0,
                        excess < align,
                        padding == ((align - excess) as usize) & ((align - 1) as usize);
                lemma_mod_add_multiples_vanish(rounded as int, align as int);
                assert forall|aligned: int| #[trigger] self.aligns(aligned) && address <= aligned implies address + padding <= aligned by {
                    if aligned < address + padding {
                        lemma_aligned_apart(aligned, address + padding, align as int);
                    }
                }
            }

            padding
        }

        pub(crate) fn is_aligned(&self, address: usize) -> (aligned: bool)
            ensures aligned ==> self.aligns(address as int),
            opens_invariants none
            no_unwind
        {
            self.round_down(address) == address
        }
    }
} // verus!
