#[path = "../support.rs"]
mod support;

use support::validation::*;

type Size = AlignUp<Mul<Const<3>, Const<5>>, Const<8>>;
type Valid = And<Eq<Size, Const<16>>, Le<Size, Pow<Const<2>, Const<5>>>>;

const PROOF: Proof<Valid> = Proof::verify();

fn main() {
    let _: Proof<Valid> = PROOF;
    let _: Proof<Valid> = Proof::verify();
    assert_eq!(Size::VALUE, 16);
}
