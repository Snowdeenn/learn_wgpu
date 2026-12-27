#[path = "../support.rs"]
mod collections;
use collections::validation;

use collections::memory::*;
use collections::validation::Const;

fn require_elements<Q: Quantity<Unit = ElementUnit>>()
{
}

fn main()
{
    require_elements::<<Elements<Const<4>> as ToBytes<u32>>::Output>();
}
