#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main()
{
    type R = Requirement<Bytes<Const<
    {
        usize::MAX
    }>>>;
    type S = <R as AddRequirement<Requirement<Bytes<Const<1>>>>>::Output;
    let _ = S::new();
}
