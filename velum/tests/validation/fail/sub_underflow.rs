#[path = "../support.rs"]
mod support;

use support::validation::*;

const _: usize = Sub::<Const<2>, Const<3>>::VALUE;

fn main()
{
}
