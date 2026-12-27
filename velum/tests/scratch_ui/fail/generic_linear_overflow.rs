#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main()
{
    fn write<N: velum::validation::Nat>()
    {
        let mut b = ScratchBuffer::<u8, C>::new();
        let mut s = b.begin::<P>();
        let _     = s.linear::<N>().push(1);
    }
    write::<Const<0>>();
}
