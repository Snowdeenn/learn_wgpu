#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    let _ = velum::collections::scratch::PlanProof::<u32, Empty, Elements<Const<0>>>(
        core::marker::PhantomData,
    );
}
