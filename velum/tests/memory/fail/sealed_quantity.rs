#[path = "../support.rs"]
mod collections;
use collections::validation;

use collections::memory::*;
use collections::validation::Const;

struct Forged;

impl Quantity for Forged
{
    type Unit = ByteUnit;
    type Magnitude = Const<0>;
}

fn main()
{
}
