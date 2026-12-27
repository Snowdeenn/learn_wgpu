#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main()
{
    let mut b = ScratchBuffer::<u8, C>::new();
    let mut s = b.begin::<P>();
    let mut v = s.exact::<Const<3>>().from_array([1, 2, 3]);
    let _     = v.partition_exact_mut::<2>();
}
