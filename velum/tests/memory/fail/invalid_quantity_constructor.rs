#[path = "../support.rs"]
mod collections;
use collections::validation;

use collections::memory::*;
use collections::validation::{Const, Div};

fn main() {
    let _ = Bytes::<Div<Const<1>, Const<0>>>::new();
}
