#[path = "../support.rs"]
mod support;

use support::validation::*;

const _: usize = Pow::<Const<
{
    usize::MAX
}>, Const<2>>::VALUE;

fn main()
{
}
