use super::{Gt, Le, Eq, And, Or};
use super::super::arithmetic::{Const, Rem, Sub};

pub trait Proposition {
    const VALUE: bool;
}

pub struct True;
pub struct False;

impl Proposition for True {
    const VALUE: bool = true;
}

impl Proposition for False {
    const VALUE: bool = false;
}

pub type FitsIn<Required, Capacity> = Le<Required, Capacity>;
pub type NonZero<N> = Gt<N, Const<0>>;
pub type MultipleOf<N, M> = And<
    NonZero<M>,
    Eq<Rem<N, M>, Const<0>>
>;
pub type WithIn<Offset, Size, Capacity> = And<
    Le<Offset, Capacity>,
    Le<Size, Sub<Capacity, Offset>>
>;
pub type Distjoint<StartA, EndA, StartB, EndB> = Or<
    Le<EndA, StartB>,
    Le<EndB, StartA>
>;
