#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main()
{
    let mut b = ScratchBuffer::<u8, C>::new();
    let s     = b.begin::<P>();
    let mut f = s.finish();
    let _     = f.bounded::<Const<1>>();
}
