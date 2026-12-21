#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    AlignedLayout::<TypeLayout<u64>, Const<1>>::validate();
}
