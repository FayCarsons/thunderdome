//! Raw `Allocator` calls that follow the caller contract, checked against a model:
//! every live block in bounds, aligned, disjoint, and its contents preserved.
use arena::{Arena, Buffer, Down, Up};
use core::alloc::{Allocator, Layout};
use core::ptr::NonNull;
use proptest::prelude::*;

const N: usize = 256;

#[derive(Debug, Clone)]
enum Op {
    Alloc(usize, u32),
    Zeroed(usize, u32),
    Free(usize),
    Grow(usize, usize, u32, bool),
    Shrink(usize, usize, u32),
}

fn op() -> impl Strategy<Value = Op> {
    let size = prop_oneof![Just(0usize), 0..48usize, 0..300usize];
    let shift = 0..8u32; // alignments up to 128, beyond the buffer's 16
    prop_oneof![
        3 => (size.clone(), shift.clone()).prop_map(|(s, a)| Op::Alloc(s, a)),
        1 => (size.clone(), shift.clone()).prop_map(|(s, a)| Op::Zeroed(s, a)),
        3 => any::<usize>().prop_map(Op::Free),
        2 => (any::<usize>(), 0..64usize, shift.clone(), any::<bool>()).prop_map(|(i, s, a, z)| Op::Grow(i, s, a, z)),
        2 => (any::<usize>(), 0..64usize, shift).prop_map(|(i, s, a)| Op::Shrink(i, s, a)),
    ]
}

struct Live {
    ptr: NonNull<u8>,
    layout: Layout,
    tag: u8,
}

fn fill(b: &Live) {
    unsafe { b.ptr.as_ptr().write_bytes(b.tag, b.layout.size()) }
}

macro_rules! run_fn { ($name:ident, $Dir:ty) => {
fn $name(ops: Vec<Op>) -> Result<(), TestCaseError> {
    type Dir = $Dir;
    let mut buffer = Buffer::<N>::new();
    let arena = Arena::<N, Dir>::new(&mut buffer);
    let a = &arena;
    let mut live: Vec<Live> = Vec::new();
    let mut tag = 1u8;
    let mut next_tag = || { tag = tag.wrapping_add(1).max(1); tag };

    let check = |live: &Vec<Live>, a: &Arena<N, Dir>| -> Result<(), TestCaseError> {
        let used: usize = live.iter().map(|b| b.layout.size()).sum();
        prop_assert!(a.remaining() <= N);
        prop_assert!(used <= N, "live bytes {} exceed capacity", used);
        for (i, x) in live.iter().enumerate() {
            prop_assert_eq!(x.ptr.as_ptr().addr() % x.layout.align(), 0, "misaligned");
            let bytes = unsafe { core::slice::from_raw_parts(x.ptr.as_ptr(), x.layout.size()) };
            prop_assert!(bytes.iter().all(|&b| b == x.tag), "block {} clobbered", i);
            for y in &live[i + 1..] {
                if x.layout.size() == 0 || y.layout.size() == 0 { continue; }
                let (xs, ys) = (x.ptr.as_ptr().addr(), y.ptr.as_ptr().addr());
                prop_assert!(xs + x.layout.size() <= ys || ys + y.layout.size() <= xs, "overlap");
            }
        }
        Ok(())
    };

    for op in ops {
        match op {
            Op::Alloc(s, sh) | Op::Zeroed(s, sh) => {
                let zeroed = matches!(op, Op::Zeroed(..));
                let layout = Layout::from_size_align(s, 1 << sh).unwrap();
                let r = if zeroed { a.allocate_zeroed(layout) } else { a.allocate(layout) };
                if let Ok(p) = r {
                    prop_assert_eq!(p.len(), s);
                    if zeroed {
                        let bytes = unsafe { p.as_ref() };
                        prop_assert!(bytes.iter().all(|&b| b == 0));
                    }
                    let b = Live { ptr: p.cast(), layout, tag: next_tag() };
                    fill(&b);
                    live.push(b);
                }
            }
            Op::Free(i) if !live.is_empty() => {
                let b = live.remove(i % live.len());
                unsafe { a.deallocate(b.ptr, b.layout) };
            }
            Op::Grow(i, extra, sh, zeroed) if !live.is_empty() => {
                let i = i % live.len();
                let old = live[i].layout;
                let new = Layout::from_size_align(old.size() + extra, 1 << sh).unwrap();
                let r = unsafe {
                    if zeroed { a.grow_zeroed(live[i].ptr, old, new) } else { a.grow(live[i].ptr, old, new) }
                };
                match r {
                    Ok(p) => {
                        let bytes = unsafe { p.as_ref() };
                        prop_assert!(bytes[..old.size()].iter().all(|&b| b == live[i].tag), "grow lost data");
                        if zeroed { prop_assert!(bytes[old.size()..].iter().all(|&b| b == 0), "grow_zeroed not zero"); }
                        live[i].ptr = p.cast();
                        live[i].layout = new;
                        fill(&live[i]);
                    }
                    Err(_) => {}
                }
            }
            Op::Shrink(i, less, sh) if !live.is_empty() => {
                let i = i % live.len();
                let old = live[i].layout;
                let new = Layout::from_size_align(old.size().saturating_sub(less), 1 << sh).unwrap();
                if let Ok(p) = unsafe { a.shrink(live[i].ptr, old, new) } {
                    let bytes = unsafe { p.as_ref() };
                    prop_assert!(bytes.iter().all(|&b| b == live[i].tag), "shrink lost data");
                    live[i].ptr = p.cast();
                    live[i].layout = new;
                }
            }
            _ => {}
        }
        check(&live, a)?;
    }
    Ok(())
}
}}
run_fn!(run_down, Down);
run_fn!(run_up, Up);

proptest! {
    #![proptest_config(ProptestConfig { cases: std::env::var("HAMMER_CASES").ok().and_then(|c| c.parse().ok()).unwrap_or(20000), ..ProptestConfig::default() })]
    #[test] fn hammer_down(ops in prop::collection::vec(op(), 1..120)) { run_down(ops)?; }
    #[test] fn hammer_up(ops in prop::collection::vec(op(), 1..120)) { run_up(ops)?; }
}
