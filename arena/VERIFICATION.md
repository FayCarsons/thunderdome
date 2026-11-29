# Verification

## Proven

`cargo verus verify -p arena` proves the core safe and complete. Safe: blocks are disjoint, inside the buffer and aligned, and the arena's invariant holds after every operation, in both directions.

## Trusted

- `Buffer::claim`: `&mut` grants the buffer's `N` bytes, at a non-null address that doesn't wrap.
- `Arena::reclaim`: after `clear(&mut self)`, every byte is free.
- `Layout::from_core`: alignment is a power of two.
- `allocator.rs`: all unverified code. It assumes the permissions `Allocator`'s caller contract implies, and copies and zeroes bytes, which `PointsToRaw` can't express.

## Completeness

Also proven, for `carve` and `release` in both directions:

- `carve` returns `None` only if no aligned position fits in the free region. When it returns a block, the free region shrinks by less than the block's size plus its alignment, so the block sits as close to the bump position as alignment allows.
- `release` returns `None` only if the block doesn't touch the free region at the bump position.

### Limit

The bump position lives inside a `LocalInvariant`, so `Arena`'s contracts can't mention it, and completeness can't be stated at the `Arena` level without giving the arena a ghost view of its state. `Arena`'s pass-through of `carve` and `release` is checked by reading.

## Tests

- `vecs`: `allocator.rs`'s copying, against `std`'s `Vec`.
- `zeroed`: `allocator.rs`'s zeroing.
