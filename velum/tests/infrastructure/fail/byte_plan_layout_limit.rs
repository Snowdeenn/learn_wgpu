#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main()
{
    type P = Requirement<Bytes<Const<
    {
        isize::MAX as usize + 1
    }>>>;
    let _ = <P as ValidatePlan<Budget<Bytes<Const<
    {
        usize::MAX
    }>>>>>::validate_plan();
}
