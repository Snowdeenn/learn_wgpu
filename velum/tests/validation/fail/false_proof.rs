#[path = "../support.rs"]
mod support;

use support::validation::*;

const _: Proof<False> = Proof::verify();

fn main()
{
}
