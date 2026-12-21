#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    type P = LayoutPlan<AlignedLayout<TypeLayout<u32>, Const<64>>>;
    let _ = ScratchBuffer::<u32, Elements<Const<16>>>::try_new_for::<P>();
}
