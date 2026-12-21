#[path = "../support.rs"]
mod collections;
use collections::validation;

use collections::memory::*;
use collections::validation::Const;

fn main() {
    let _ = <Bytes<Const<0>> as ToElementsFloor<()>>::to_elements_floor();
}
