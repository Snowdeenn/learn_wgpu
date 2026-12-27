#[path = "../support.rs"]
mod support;

use support::validation::*;

const _: usize = Rem::<Const<1>, Const<0>>::VALUE;

fn main()
{
}
