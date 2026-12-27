#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main()
{
    let _ = ScratchBuffer::<u64, Elements<Const<
    {
        usize::MAX
    }>>>::try_new();
}
