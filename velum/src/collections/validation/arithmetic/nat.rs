pub trait Nat {
    const VALUE: usize;
}

pub struct Const<const N: usize>;

impl<const N: usize> Nat for Const<N> {
    const VALUE: usize = N;
}
