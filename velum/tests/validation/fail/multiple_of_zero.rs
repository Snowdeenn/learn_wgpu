#[path = "../support.rs"]
mod support;

use support::propositions::MultipleOf;
use support::validation::{Const, Proposition};

const _: bool = MultipleOf::<Const<12>, Const<0>>::VALUE;

fn main()
{
}
