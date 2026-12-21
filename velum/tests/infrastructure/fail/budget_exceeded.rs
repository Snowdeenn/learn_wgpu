#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    type P = Requirement<Elements<Const<9>>>;
    let _ = ScratchBuffer::<u32, Elements<Const<8>>>::try_new_for::<P>();
}
