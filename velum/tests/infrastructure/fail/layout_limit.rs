#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main()
{
    let _ = ScratchBuffer::<u8, Elements<Const<
    {
        isize::MAX as usize + 1
    }>>>::try_new();
}
