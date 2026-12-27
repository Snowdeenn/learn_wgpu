use super::{Gt, Le, Eq, And, Or};
use super::super::arithmetic::{Const, Rem, Sub};

pub trait Proposition
{
    const VALUE: bool;
}

pub struct True;
pub struct False;

impl Proposition for True
{
    const VALUE: bool = true;
}

impl Proposition for False
{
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

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn capacity_and_nonzero_predicates()
    {
        assert!(FitsIn::<Const<0>, Const<0>>::VALUE);
        assert!(FitsIn::<Const<8>, Const<8>>::VALUE);
        assert!(!FitsIn::<Const<9>, Const<8>>::VALUE);
        assert!(!NonZero::<Const<0>>::VALUE);
        assert!(NonZero::<Const<{ usize::MAX }>>::VALUE);
    }

    #[test]
    fn multiple_of_checks_divisibility()
    {
        assert!(MultipleOf::<Const<12>, Const<4>>::VALUE);
        assert!(MultipleOf::<Const<0>, Const<4>>::VALUE);
        assert!(!MultipleOf::<Const<13>, Const<4>>::VALUE);
    }

    #[test]
    fn within_checks_size_and_boundaries()
    {
        assert!(WithIn::<Const<3>, Const<5>, Const<8>>::VALUE);
        assert!(WithIn::<Const<8>, Const<0>, Const<8>>::VALUE);
        assert!(WithIn::<Const<0>, Const<0>, Const<0>>::VALUE);
        assert!(!WithIn::<Const<3>, Const<6>, Const<8>>::VALUE);
    }

    #[test]
    fn disjoint_ranges_allow_touching_endpoints()
    {
        assert!(Distjoint::<Const<0>, Const<3>, Const<5>, Const<8>>::VALUE);
        assert!(Distjoint::<Const<5>, Const<8>, Const<0>, Const<3>>::VALUE);
        assert!(Distjoint::<Const<0>, Const<5>, Const<5>, Const<8>>::VALUE);
        assert!(!Distjoint::<Const<0>, Const<6>, Const<5>, Const<8>>::VALUE);
        assert!(!Distjoint::<Const<0>, Const<8>, Const<2>, Const<4>>::VALUE);
    }
}
