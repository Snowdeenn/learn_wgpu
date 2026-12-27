#[path = "../support.rs"]
mod collections;
use collections::validation;

use collections::memory::*;
use collections::validation::Const;

fn main()
{
    let _ = <Elements<Const<
    {
        usize::MAX
    }>> as ToBytes<u32>>::to_bytes();
}
