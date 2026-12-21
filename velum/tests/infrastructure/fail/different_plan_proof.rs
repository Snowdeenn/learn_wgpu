#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    type P = Requirement<Elements<Const<1>>>;
    type Q = Requirement<Elements<Const<2>>>;
    let p = velum::collections::scratch::PlanProof::<u32, P, Elements<Const<8>>>::new();
    let _ = ScratchBuffer::<u32, Elements<Const<8>>>::try_new_with::<Q>(p);
}
