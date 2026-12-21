#[path = "../support.rs"]
mod support;

use support::validation::*;

type Valid = And<Le<Const<9>, Const<8>>, Eq<Rem<Const<9>, Const<4>>, Const<0>>>;

fn main() {
    let _: Proof<Valid> = Proof::verify();
}
