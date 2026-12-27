#[path = "../support.rs"]
mod support;

use support::propositions::WithIn;
use support::validation::{Const, Proposition};

const _: bool = WithIn::<Const<9>, Const<0>, Const<8>>::VALUE;

fn main()
{
}
