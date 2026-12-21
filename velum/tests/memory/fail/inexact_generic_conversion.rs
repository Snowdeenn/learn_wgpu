#[path = "../support.rs"]
mod collections;
use collections::validation;

use collections::memory::*;
use collections::validation::Const;

fn convert<Q: ToElementsExact<T>, T>() -> Q::Output {
    Q::to_elements_exact()
}

fn main() {
    // The result is discarded, but validation must still fail during codegen.
    let _ = convert::<Bytes<Const<7>>, u32>();
}
