use velum::{memory::*, validation::Const};
fn main() {
    let _ = CombinedAlignment::<Const<3>, Const<4>>::new();
}
