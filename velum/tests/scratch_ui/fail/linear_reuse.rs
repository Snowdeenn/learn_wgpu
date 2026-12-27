#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main()
{
    let mut b = ScratchBuffer::<u8, C>::new();
    let mut s = b.begin::<P>();
    let w     = s.linear::<Const<2>>();
    let x     = w.push(1);
    let _     = w.push(2);
    drop(x);
}
