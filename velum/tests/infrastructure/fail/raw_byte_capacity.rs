#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    let _ = ScratchBuffer::<u32, Bytes<Const<16>>>::try_new();
}
