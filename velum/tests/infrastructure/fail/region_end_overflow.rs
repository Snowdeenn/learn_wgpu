#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main()
{
    let _ = Proof::<ValidRegion<ByteRegion<Const<
    {
        usize::MAX
    }>, Const<1>>>>::verify();
}
