#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main()
{
    fn make<T, C: CountQuantity<Unit = ElementUnit>>()
    {
        let _ = ScratchBuffer::<T, C>::try_new();
    }
    make::<u64, Elements<Const<
    {
        usize::MAX
    }>>>();
}
