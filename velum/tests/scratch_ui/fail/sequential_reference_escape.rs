#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main()
{
    type A = Requirement<Elements<Const<2>>>;
    type Plan = Sequential<A, A>;
    let mut b = ScratchBuffer::<u8, C>::new();
    let mut s = b.begin::<Plan>();
    let _     = s.run(|root| root.sequential(|leaf| leaf.exact().from_array([1, 2]), |_| ()));
}
