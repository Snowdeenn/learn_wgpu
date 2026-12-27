#[path = "../support.rs"]
mod support;

use support::validation::*;

const _: usize = AlignUp::<Const<0>, Const<0>>::VALUE;

fn main()
{
}
