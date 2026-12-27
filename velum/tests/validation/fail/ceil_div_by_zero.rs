#[path = "../support.rs"]
mod support;

use support::validation::*;

const _: usize = CeilDiv::<Const<1>, Const<0>>::VALUE;

fn main()
{
}
