#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main()
{
    type Plan = RegionPair<ElementRegion<Const<0>, Const<1>>, ElementRegion<Const<4>, Const<1>>>;
    let mut b = ScratchBuffer::<u8, C>::new();
    let _     = b.begin::<Plan>();
}
