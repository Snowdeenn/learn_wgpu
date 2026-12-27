#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main()
{
    let mut b  = ScratchBuffer::<u8, C>::new();
    let mut s  = b.begin::<P>();
    let mut cp = s.checkpoint();
    cp.rollback();
    let _ = cp.bounded::<Const<1>>();
}
