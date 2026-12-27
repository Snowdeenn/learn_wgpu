// The validation module is private. Load its actual sources without changing
// the library's visibility for the compile tests.
#![allow(dead_code, unused_imports)]

#[path = "../../src/collections/validation/mod.rs"]
pub mod validation;

// Also load the private aliases with the same arithmetic and predicate types.
mod arithmetic
{
    pub use super::validation::{Const, Rem, Sub};
}

mod logic
{
    use super::validation::{And, Eq, Gt, Le, Or};

    pub mod propositions
    {
        include!("../../src/collections/validation/logic/propostion.rs")
        ;
    }
}

pub use logic::propositions;
