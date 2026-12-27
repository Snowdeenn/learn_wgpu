#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main()
{
    type P = RepeatConcurrent<Requirement<Elements<Const<
    {
        usize::MAX
    }>>>, Const<2>>;
    let _ = ScratchBuffer::<(), Elements<Const<
    {
        usize::MAX
    }>>>::try_new_for::<P>();
}
