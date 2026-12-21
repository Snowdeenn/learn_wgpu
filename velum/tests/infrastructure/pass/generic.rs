use velum::{
    memory::*,
    validation::{Add, Const, Proof},
    ScratchBuffer,
};
fn make<T, C: CountQuantity<Unit = ElementUnit>>() -> ScratchBuffer<T, C> {
    ScratchBuffer::new()
}
fn main() {
    let _ = make::<String, Elements<Const<8>>>();
    type P = Sequential<Requirement<Elements<Const<4>>>, Requirement<Elements<Const<8>>>>;
    let _ = ScratchBuffer::<String, Elements<Const<8>>>::try_new_for::<P>().unwrap();
}
