#[path = "../support.rs"]
mod support;

use support::validation::*;

const _: usize = Add::<Const<
{
    usize::MAX
}>, Const<1>>::VALUE;

fn main()
{
}
