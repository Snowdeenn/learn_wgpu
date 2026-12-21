#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    type B = Budget<Bytes<Const<3>>>;
    type R = Requirement<Bytes<Const<4>>>;
    let _ = <B as Remaining<R>>::remaining();
}
