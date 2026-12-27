#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main()
{
    type A = Requirement<Elements<Const<2>>>;
    let mut b = ScratchBuffer::<u8, C>::new();
    let mut s = b.begin::<Either<A, A>>();
    s.run(|root|
        {
            root.left(|_| ());
            root.right(|_| ());
        });
}
