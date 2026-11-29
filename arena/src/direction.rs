use vstd::prelude::*;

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

    pub(crate) open spec fn carves(old: Span, new: Span, base: usize, layout: &Layout, block: int) -> bool {
        &&& fits(old, base, layout, block)
        &&& old.start <= new.start <= new.end <= old.end
        &&& (new.end <= block || block + layout.size() <= new.start)
        &&& old.len() - new.len() < layout.size() + layout.align()
    }

    pub(crate) open spec fn is_top(position: usize, free: Span, block: Span) -> bool {
        ||| (block.end == free.start && free.start == position)
        ||| (block.start == free.end && free.end == position)
    }

    pub(crate) open spec fn releases(position: usize, old: Span, new: Span, block: Span) -> bool {
        &&& old.start <= old.end
        &&& is_top(position, old, block)
        &&& new == if block.end == old.start {
                    Span { start: block.start, end: old.end }
                   } else {
                    Span { start: old.start, end: block.end }
                   }
    }

    pub(crate) trait Direction: Copy {
        spec fn free(position: usize, capacity: usize) -> Span;

        fn initial(capacity: usize) -> (position: usize)
            ensures
                position <= capacity,
                Self::free(position, capacity) == (Span { start: 0, end: capacity as int });

        fn free_bytes(position: usize, capacity: usize) -> (bytes: usize)
            requires position <= capacity,
            ensures
                bytes == Self::free(position, capacity).len(),
                bytes <= capacity,
            opens_invariants none
            no_unwind;

        fn carve(position: usize, capacity: usize, base: usize, layout: &Layout) -> (carved: Option<(usize, usize)>)
            requires
                position <= capacity,
                base + capacity <= usize::MAX,
            ensures
                match carved {
                    Some((next, block)) => {
                        &&& next <= capacity
                        &&& block + layout.size() <= capacity
                        &&& carves(Self::free(position, capacity), Self::free(next, capacity), base, layout, block as int)
                    },
                    None => forall|block: int| !fits(Self::free(position, capacity), base, layout, block),
                },
            opens_invariants none
            no_unwind;

        fn release(position: usize, capacity: usize, start: usize, size: usize) -> (released: Option<usize>)
            requires
                position <= capacity,
                start + size <= capacity,
            ensures
                match released {
                    Some(next) => {
                        &&& next <= capacity
                        &&& releases(position, Self::free(position, capacity), Self::free(next, capacity), block_span(start, size))
                    },
                    None => !is_top(position, Self::free(position, capacity), block_span(start, size)),
                },
            opens_invariants none
            no_unwind;
    }

    #[derive(Debug, Clone, Copy)]
    pub struct Up;

    #[derive(Debug, Clone, Copy)]
    pub struct Down;

    impl Direction for Down {
        open spec fn free(position: usize, capacity: usize) -> Span {
            Span { start: 0, end: position as int }
        }

        fn initial(capacity: usize) -> (position: usize) {
            capacity
        }

        fn free_bytes(position: usize, _: usize) -> (bytes: usize) {
            position
        }

        fn carve(position: usize, capacity: usize, base: usize, layout: &Layout) -> (carved: Option<(usize, usize)>) {
            if layout.size() > position {
                return None;
            }

            let address = layout.round_down(base + (position - layout.size()));
            if address < base {
                return None;
            }

            let block = address - base;
            Some((block, block))
        }

        fn release(position: usize, capacity: usize, start: usize, size: usize) -> (released: Option<usize>) {
            if start == position {
                Some(position + size)
            } else {
                None
            }
        }
    }

    impl Direction for Up {
        open spec fn free(position: usize, capacity: usize) -> Span {
            Span { start: position as int, end: capacity as int }
        }

        fn initial(_: usize) -> (position: usize) {
            0
        }

        fn free_bytes(position: usize, capacity: usize) -> (bytes: usize) {
            capacity - position
        }

        fn carve(position: usize, capacity: usize, base: usize, layout: &Layout) -> (carved: Option<(usize, usize)>) {
            let free = capacity - position;
            let padding = layout.padding(base + position);
            if padding > free || layout.size() > free - padding {
                return None;
            }

            let block = position + padding;
            Some((block + layout.size(), block))
        }

        fn release(position: usize, capacity: usize, start: usize, size: usize) -> (released: Option<usize>) {
            if start + size == position {
                Some(start)
            } else {
                None
            }
        }
    }
} // verus!
