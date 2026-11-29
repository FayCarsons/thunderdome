use super::CAPACITY;
use crate::arena::{Arena, Buffer};
use crate::direction::{Direction, Down, Up};
use proptest::prelude::*;
use proptest::sample::Index;
use std::vec::Vec;

const VECS: usize = 3;

#[derive(Debug, Clone)]
enum VecOp {
    Push(usize, u32),
    Pop(usize),
    Truncate(usize, Index),
    ShrinkToFit(usize),
    Reserve(usize, usize),
}

fn vec_op() -> impl Strategy<Value = VecOp> {
    let which = 0..VECS;
    prop_oneof![
        4 => (which.clone(), any::<u32>()).prop_map(|(i, x)| VecOp::Push(i, x)),
        1 => which.clone().prop_map(VecOp::Pop),
        1 => (which.clone(), any::<Index>()).prop_map(|(i, at)| VecOp::Truncate(i, at)),
        1 => which.clone().prop_map(VecOp::ShrinkToFit),
        1 => (which, 0..32usize).prop_map(|(i, n)| VecOp::Reserve(i, n)),
    ]
}

/// Reserving may fail when full: that's the only allowed difference.
fn vecs_match_std<Dir>(ops: Vec<VecOp>) -> Result<(), TestCaseError>
where
    Dir: Direction,
{
    let mut buffer = Buffer::<CAPACITY>::new();
    let arena = Arena::<CAPACITY, Dir>::new(&mut buffer);
    let mut ours: [Vec<u32, &Arena<CAPACITY, Dir>>; VECS] =
        core::array::from_fn(|_| Vec::new_in(&arena));
    let mut theirs: [Vec<u32>; VECS] = Default::default();

    for op in ops {
        match op {
            VecOp::Push(i, x) => {
                if ours[i].try_reserve(1).is_ok() {
                    ours[i].push(x);
                    theirs[i].push(x);
                }
            }
            VecOp::Pop(i) => prop_assert_eq!(ours[i].pop(), theirs[i].pop()),
            VecOp::Truncate(i, at) => {
                let len = at.index(theirs[i].len() + 1);
                ours[i].truncate(len);
                theirs[i].truncate(len);
            }
            VecOp::ShrinkToFit(i) => ours[i].shrink_to_fit(),
            VecOp::Reserve(i, n) => {
                let _ = ours[i].try_reserve(n);
            }
        }

        for (ours, theirs) in ours.iter().zip(&theirs) {
            prop_assert_eq!(ours.as_slice(), theirs.as_slice());
        }
    }

    Ok(())
}

proptest! {
    #[test]
    fn vecs_match_std_bumping_down(ops in prop::collection::vec(vec_op(), 1..200)) {
        vecs_match_std::<Down>(ops)?;
    }

    #[test]
    fn vecs_match_std_bumping_up(ops in prop::collection::vec(vec_op(), 1..200)) {
        vecs_match_std::<Up>(ops)?;
    }
}
