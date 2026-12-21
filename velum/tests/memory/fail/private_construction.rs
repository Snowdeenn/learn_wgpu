#[path = "../support.rs"]
mod collections;
use collections::validation;

use core::marker::PhantomData;

use collections::memory::*;
use collections::validation::Const;

fn main() {
    let _ = Bytes::<Const<4>>(PhantomData);
}
