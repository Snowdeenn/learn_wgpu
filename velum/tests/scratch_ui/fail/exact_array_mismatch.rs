#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main()
{
    let mut b = ScratchBuffer::<u8, C>::new();
    let mut s = b.begin::<P>();
    let _     = s.exact::<Const<2>>().from_array([1]);
}
