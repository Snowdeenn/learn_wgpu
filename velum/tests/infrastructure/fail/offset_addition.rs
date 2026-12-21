#![allow(unused_imports)]
use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn main() {
    type Q = <ByteOffset<Const<1>> as QAdd<ByteOffset<Const<2>>>>::Output;
    let _ = core::marker::PhantomData::<Q>;
}
