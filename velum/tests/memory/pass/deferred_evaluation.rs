#[path = "../support.rs"]
mod collections;
use collections::validation;

use core::marker::PhantomData;

use collections::memory::*;
use collections::validation::{Add, Const};

fn main()
{
    // Type-level transformations are deliberately not proofs of validity.
    type Overflow = <Elements<Const<
    {
        usize::MAX
    }>> as ToBytes<u32>>::Output;
    type InvalidInput = <Elements<Add<Const<
    {
        usize::MAX
    }>, Const<1>>> as ToBytes<()>>::Output;
    type Inexact = <Bytes<Const<3>> as ToElementsExact<u32>>::Output;
    type Zst = <Bytes<Const<0>> as ToElementsFloor<()>>::Output;
    let _ = PhantomData::<(Overflow, InvalidInput, Inexact, Zst)>;
}
