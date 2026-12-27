#[path = "../support.rs"]
mod collections;
use collections::validation;

use collections::memory::*;
use collections::validation::{Add, Const};

fn main()
{
    // Multiplication by a ZST size must not hide an invalid input expression.
    let _ = <Elements<Add<Const<
    {
        usize::MAX
    }>, Const<1>>> as ToBytes<()>>::to_bytes();
}
