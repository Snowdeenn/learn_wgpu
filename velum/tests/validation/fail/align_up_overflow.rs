#[path = "../support.rs"]
mod support;

use support::validation::*;

const _: usize = AlignUp::<Const<
{
    usize::MAX
}>, Const<2>>::VALUE;

fn main()
{
}
