#[path = "../support.rs"]
mod collections;
use collections::validation;

use collections::memory::*;
use collections::validation::Const;

fn main() {
    let _ = <Bytes<Const<4>> as ToBytes<u32>>::to_bytes();
    let _ = <Elements<Const<4>> as ToElementsFloor<u32>>::to_elements_floor();
    let _ = <Alignment<Const<4>> as ToElementsCeil<u32>>::to_elements_ceil();
    let _ = <ByteOffset<Const<4>> as ToElementsExact<u32>>::to_elements_exact();
    let _ = <ElementOffset<Const<4>> as ToBytes<u32>>::to_bytes();
}
