mod connectors;
mod predicates;
mod propostion;

pub use connectors::{And, If, Implies, Not, Or, Xor};
pub use predicates::{Eq, Ge, Gt, Le, Lt, Ne};
pub use propostion::{False, Proposition, True};
