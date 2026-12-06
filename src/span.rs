use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use crate::layout::Layout;

verus! {
    pub(crate) ghost struct Span {
        pub start: int,
        pub end: int,
    }

    impl Span {
        pub(crate) open spec fn len(self) -> int {
            self.end - self.start
        }
    }

    pub(crate) open spec fn block_span(start: usize, size: usize) -> Span {
        Span { start: start as int, end: start + size }
    }

    pub(crate) open spec fn fits(free: Span, base: usize, layout: &Layout, block: int) -> bool {
        &&& free.start <= block
        &&& block + layout.size() <= free.end
        &&& layout.aligns(base + block)
    }
} // verus!
