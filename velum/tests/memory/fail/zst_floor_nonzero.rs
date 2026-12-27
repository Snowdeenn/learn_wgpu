#[path = "../support.rs"]
mod collections;
use collections::validation;

use collections::memory::*;
use collections::validation::Const;

type Output = <Bytes<Const<8>> as ToElementsFloor<()>>::Output;
const _: usize = Output::VALUE;

fn main()
{
}
