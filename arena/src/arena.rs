use core::marker::PhantomData;
use core::mem::MaybeUninit;
use vstd::cell::CellId;
use vstd::cell::pcell::{PCell, PointsTo};
use vstd::invariant::{InvariantPredicate, LocalInvariant};
use vstd::open_local_invariant;
use vstd::prelude::*;
use vstd::raw_ptr::{PointsToRaw, Provenance};

use crate::direction::{Direction, Down};
#[cfg(verus_keep_ghost)]
use crate::direction::{Span, block_span, carves, releases};
use crate::layout::Layout;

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
        fn claim(&mut self) -> ((base, memory): (*mut u8, Tracked<PointsToRaw>))
            ensures
                memory@.is_range(base@.addr as int, N as int),
                memory@.provenance() == base@.provenance,
                base@.addr != 0,
                base@.addr + N <= usize::MAX,
        {
            (self.0.as_mut_ptr().cast(), Tracked::assume_new())
        }
    }

    tracked struct State {
        tracked position: PointsTo<usize>,
        tracked free: PointsToRaw,
    }

    struct Key {
        cell: CellId,
        base: usize,
        provenance: Provenance,
    }

    spec fn covers(memory: PointsToRaw, key: Key, span: Span) -> bool {
        &&& memory.provenance() == key.provenance
        &&& memory.is_range(key.base + span.start, span.len())
    }

    spec fn covers_free<const N: usize, Dir: Direction>(free: PointsToRaw, key: Key, position: usize) -> bool {
        position <= N && covers(free, key, Dir::free(position, N))
    }

    struct Coupling<const N: usize, Dir>(PhantomData<Dir>);

    impl<const N: usize, Dir: Direction> InvariantPredicate<Key, State> for Coupling<N, Dir> {
        closed spec fn inv(key: Key, state: State) -> bool {
            &&& state.position.id() == key.cell
            &&& covers_free::<N, Dir>(state.free, key, *state.position.value())
        }
    }

    proof fn join_permission<const N: usize, Dir: Direction>(
        tracked free: PointsToRaw,
        tracked block: PointsToRaw,
        key: Key,
        from: usize,
        next: usize,
        span: Span,
    ) -> (tracked joined: PointsToRaw)
        requires
            covers_free::<N, Dir>(free, key, from),
            covers(block, key, span),
            span.start <= span.end,
            next <= N,
            releases(from, Dir::free(from, N), Dir::free(next, N), span),
        ensures covers_free::<N, Dir>(joined, key, next),
    {
        let new = Dir::free(next, N);
        let tracked joined = free.join(block);
        assert(joined.dom() =~= Set::range(key.base + new.start, key.base + new.end));

        joined
    }

    pub struct Arena<'buffer, const N: usize, Dir = Down>
    where
        Dir: Direction,
    {
        base: *mut u8,
        position: PCell<usize>,
        state: Tracked<LocalInvariant<Key, State, Coupling<N, Dir>>>,
        buffer: PhantomData<&'buffer mut Buffer<N>>,
    }

    impl<'buffer, const N: usize, Dir> Arena<'buffer, N, Dir>
    where
        Dir: Direction,
    {
        #[verifier::type_invariant]
        spec fn well_formed(self) -> bool {
            &&& self.state@.constant() == self.key()
            &&& self.base@.addr != 0
            &&& self.base@.addr + N <= usize::MAX
        }

        closed spec fn key(self) -> Key {
            Key { cell: self.position.id(), base: self.base@.addr, provenance: self.base@.provenance }
        }

        pub(crate) closed spec fn is_block(self, pointer: *mut u8, size: usize, block: PointsToRaw) -> bool {
            &&& block.is_range(pointer@.addr as int, size as int)
            &&& block.provenance() == pointer@.provenance
            &&& pointer@.provenance == self.base@.provenance
            &&& self.base@.addr <= pointer@.addr
            &&& pointer@.addr + size <= self.base@.addr + N
        }

        pub(crate) closed spec fn is_aligned_block(self, pointer: *mut u8, layout: &Layout, block: PointsToRaw) -> bool {
            &&& self.is_block(pointer, layout.size(), block)
            &&& pointer@.addr != 0
            &&& layout.aligns(pointer@.addr as int)
        }

        pub fn new(buffer: &'buffer mut Buffer<N>) -> Self {
            let (base, free) = buffer.claim();
            Self::fresh(base, free)
        }

        fn fresh(base: *mut u8, Tracked(free): Tracked<PointsToRaw>) -> (arena: Self)
            requires
                free.is_range(base@.addr as int, N as int),
                free.provenance() == base@.provenance,
                base@.addr != 0,
                base@.addr + N <= usize::MAX,
            ensures arena.base == base,
        {
            let (position, Tracked(permission)) = PCell::new(Dir::initial(N));
            let tracked state = State { position: permission, free };
            let ghost key = Key { cell: position.id(), base: base@.addr, provenance: base@.provenance };
            let tracked invariant = LocalInvariant::new(key, state, 0);

            Self { base, position, state: Tracked(invariant), buffer: PhantomData }
        }

        pub(crate) fn base(&self) -> *mut u8 {
            self.base
        }

        pub fn remaining(&self) -> (remaining: usize)
            ensures remaining <= N,
        {
            proof { use_type_invariant(self); }

            let remaining;
            open_local_invariant!(self.state.borrow() => state => {
                remaining = Dir::free_bytes(self.position.read(Tracked(&state.position)), N);
            });

            remaining
        }

        pub fn allocated(&self) -> usize {
            N - self.remaining()
        }

        // Trusted: `&mut self` means no block borrowed from the arena is still in
        // use, so every byte is free again.
        #[verifier::external_body]
        fn reclaim(&mut self) -> (memory: Tracked<PointsToRaw>)
            ensures
                *final(self) == *old(self),
                memory@.is_range(old(self).base@.addr as int, N as int),
                memory@.provenance() == old(self).base@.provenance,
        {
            Tracked::assume_new()
        }

        pub fn clear(&mut self) {
            proof { use_type_invariant(&*self); }

            let memory = self.reclaim();
            *self = Self::fresh(self.base, memory);
        }

        pub(crate) fn allocate_block(&self, layout: &Layout) -> (allocated: Option<(*mut u8, Tracked<PointsToRaw>)>)
            ensures allocated matches Some((pointer, block)) ==> self.is_aligned_block(pointer, layout, block@),
        {
            proof { use_type_invariant(self); }

            let base = self.base.addr();
            let mut allocated = None;
            open_local_invariant!(self.state.borrow() => state => {
                let position = self.position.read(Tracked(&state.position));
                if let Some((next, start)) = Dir::carve(position, N, base, layout) {
                    allocated = Some(self.commit(Tracked(&mut state), Ghost(position), next, start, layout));
                }
            });

            allocated
        }

        pub(crate) fn release_block(&self, pointer: *mut u8, size: usize, Tracked(block): Tracked<PointsToRaw>)
            requires self.is_block(pointer, size, block),
        {
            proof { use_type_invariant(self); }

            let start = pointer.addr() - self.base.addr();
            open_local_invariant!(self.state.borrow() => state => {
                let position = self.position.read(Tracked(&state.position));
                if let Some(next) = Dir::release(position, N, start, size) {
                    proof {
                        state.free = join_permission::<N, Dir>(state.free, block, self.key(), position, next, block_span(start, size));
                    }
                    self.position.write(Tracked(&mut state.position), next);
                }
            });
        }

        pub(crate) fn resize_block(&self, pointer: *mut u8, old_size: usize, Tracked(block): Tracked<PointsToRaw>, layout: &Layout)
            -> (resized: Result<(*mut u8, Tracked<PointsToRaw>), Tracked<PointsToRaw>>)
            requires self.is_block(pointer, old_size, block),
            ensures resized matches Ok((pointer, block)) ==> self.is_aligned_block(pointer, layout, block@),
        {
            proof { use_type_invariant(self); }

            let base = self.base.addr();
            let address = pointer.addr();
            let start = address - base;
            let resized;
            open_local_invariant!(self.state.borrow() => state => {
                let position = self.position.read(Tracked(&state.position));
                let (from, popped) = match Dir::release(position, N, start, old_size) {
                    Some(popped) => (popped, true),
                    None => (position, false),
                };
                resized = if !popped && layout.size() <= old_size && layout.is_aligned(address) {
                    let tracked (kept, _) = block.split(Set::range(address as int, address + layout.size()));
                    Ok((pointer, Tracked(kept)))
                } else {
                    match Dir::carve(from, N, base, layout) {
                        Some((next, moved)) => {
                            proof {
                                if popped {
                                    state.free = join_permission::<N, Dir>(state.free, block, self.key(), position, from, block_span(start, old_size));
                                }
                            }
                            Ok(self.commit(Tracked(&mut state), Ghost(from), next, moved, layout))
                        },
                        None => Err(Tracked(block)),
                    }
                };
            });

            resized
        }

        fn commit(&self, Tracked(state): Tracked<&mut State>, Ghost(from): Ghost<usize>, next: usize, start: usize, layout: &Layout)
            -> (block: (*mut u8, Tracked<PointsToRaw>))
            requires
                old(state).position.id() == self.position.id(),
                covers_free::<N, Dir>(old(state).free, self.key(), from),
                next <= N,
                start + layout.size() <= N,
                carves(Dir::free(from, N), Dir::free(next, N), self.base@.addr, layout, start as int),
            ensures
                Coupling::<N, Dir>::inv(self.key(), *final(state)),
                self.is_aligned_block(block.0, layout, block.1@),
            opens_invariants none
            no_unwind
        {
            proof { use_type_invariant(self); }

            let base = self.base.addr();
            let ghost new = Dir::free(next, N);
            let tracked mut free = PointsToRaw::empty(self.base@.provenance);
            proof { vstd::modes::tracked_swap(&mut state.free, &mut free); }
            let tracked (kept, rest) = free.split(Set::range(base + new.start, base + new.end));
            let tracked (block, _) = rest.split(Set::range(base + start, base + start + layout.size()));
            proof { state.free = kept; }
            self.position.write(Tracked(&mut state.position), next);

            (self.base.with_addr(base + start), Tracked(block))
        }
    }
} // verus!
