#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main() {
    let mut b = ScratchBuffer::<u8, C>::new();
    let data;
    {
        let mut s = b.begin::<P>();
        data = s.exact::<Const<1>>().from_array([1]);
    }
    println!("{:?}", data.as_slice());
}
