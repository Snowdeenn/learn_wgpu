#[path = "../support.rs"]
mod support;

use support::validation::*;

const _: usize = Pow::<Const<3>, Const<
{
    usize::BITS as usize - 1
}>>::VALUE;

fn main()
{
}
