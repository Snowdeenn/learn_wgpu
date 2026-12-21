use velum::{memory::*, validation::Const};
fn main() {
    let _ = ValidatedPlan::<Empty, Budget<Elements<Const<0>>>>(core::marker::PhantomData);
}
