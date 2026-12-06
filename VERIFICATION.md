# Verification

`cargo verus verify` proves every allocator's core.

## Shared

Each allocator's verified core implements `Heap` (`src/heap.rs`), whose contract is what the `Allocator` glue relies on: an allocated block is non-null, aligned, and comes with the permission to its bytes, and releasing or resizing a block needs that permission back. Disjointness follows from permissions being linear.

- `Layout` (`src/layout.rs`): rounding and padding are proven to give the nearest aligned address in each direction.
- `Span` (`src/span.rs`): byte ranges and what it means for a layout to fit in one.

### Trusted

- `Buffer::claim`: `&mut` grants the buffer's `N` bytes, at a non-null address that doesn't wrap.
- `Layout::from_core`: alignment is a power of two.
- The `Allocator` glue in `src/heap.rs`: all unverified code. It conjures the permissions `Allocator`'s caller contract implies, and copies and zeroes bytes, which `PointsToRaw` can't express.

### Tests

The glue is tested by generic harnesses in `src/heap/proptests`, which each allocator instantiates against its own heap:

- `vecs`: copying, against `std`'s `Vec`.
- `zeroed`: zeroing.

## Arena

Safe: blocks are disjoint, inside the buffer and aligned, and the arena's invariant holds after every operation, in both directions.

### Trusted

- `Arena::reclaim`: after `clear(&mut self)`, every byte is free.

### Completeness

Also proven, for `carve` and `release` in both directions:

- `carve` returns `None` only if no aligned position fits in the free region. When it returns a block, the free region shrinks by less than the block's size plus its alignment, so the block sits as close to the bump position as alignment allows.
- `release` returns `None` only if the block doesn't touch the free region at the bump position.

#### Limit

The bump position lives inside a `LocalInvariant`, so `Arena`'s contracts can't mention it, and completeness can't be stated at the `Arena` level without giving the arena a ghost view of its state. `Arena`'s pass-through of `carve` and `release` is checked by reading.
