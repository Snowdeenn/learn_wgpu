#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    type R = Requirement<Bytes<Const<1>>>;
    type B = Budget<Elements<Const<2>>>;
    <R as FitsIn<B>>::verify();
}
