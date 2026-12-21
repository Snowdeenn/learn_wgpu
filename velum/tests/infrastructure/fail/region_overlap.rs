#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    type P = RegionPair<ByteRegion<Const<0>, Const<8>>, ByteRegion<Const<4>, Const<8>>>;
    let _ = <P as ValidatePlan<Budget<Bytes<Const<16>>>>>::validate_plan();
}
