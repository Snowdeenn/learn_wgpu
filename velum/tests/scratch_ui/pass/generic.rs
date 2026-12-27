#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn fill<N: velum::validation::Nat>(mut w: LinearWorkspace<'_, u8, N>)
{
    let _ = w.push_block([1, 2]).finish_partial();
}
fn main()
{
    let mut b = ScratchBuffer::<u8, C>::new();
    let mut s = b.begin::<P>();
    fill(s.linear::<Const<2>>());
    s.scope(|scope|
        {
            let _ = scope.exact::<Const<2>>().from_array([3, 4]);
        });
    s.finish().reset();
}
