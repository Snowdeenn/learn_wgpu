#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    let _ = Proof::<ValidRegion<ByteRegion<Const<1>, Const<4>, Const<4>>>>::verify();
}
