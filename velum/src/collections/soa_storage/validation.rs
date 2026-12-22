//! Column indices and compile-time access compatibility.

use std::marker::PhantomData;

use super::sealed;

pub struct Index<const N: usize>;

pub trait Distinct<Rhs>: sealed::Distinct<Rhs>
{
}

macro_rules! impl_distinct {
    ($head:literal, $($tail:literal),+) => {
       $(
            impl sealed::Distinct<Index<$tail>> for Index<$head> {}
            impl sealed::Distinct<Index<$head>> for Index<$tail> {}
            impl Distinct<Index<$tail>> for Index<$head> {}
            impl Distinct<Index<$head>> for Index<$tail> {}
       )+

        impl_distinct!($($tail),+);
    };

    ($last:literal) => {};
}

impl_distinct!(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);

pub trait Compatible<Rhs>: sealed::Compatible<Rhs>
{
}

pub struct Read<I>(PhantomData<I>);
pub struct Write<I>(PhantomData<I>);

impl<I, J> sealed::Compatible<Read<J>> for Read<I>
{
}
impl<I: Distinct<J>, J> sealed::Compatible<Write<J>> for Read<I>
{
}
impl<I: Distinct<J>, J> sealed::Compatible<Read<J>> for Write<I>
{
}
impl<I: Distinct<J>, J> sealed::Compatible<Write<J>> for Write<I>
{
}

impl<I, J> Compatible<Read<J>> for Read<I>
{
}
impl<I: Distinct<J>, J> Compatible<Write<J>> for Read<I>
{
}
impl<I: Distinct<J>, J> Compatible<Read<J>> for Write<I>
{
}
impl<I: Distinct<J>, J> Compatible<Write<J>> for Write<I>
{
}

/// Tous les accès du tuple sont compatibles deux à deux.
pub trait CompatibleTuple
{
}

macro_rules! impl_compatible_tuple {
    ($head:ident, $($tail:ident),+ $(,)?) => {
        impl<$head, $($tail),+> CompatibleTuple for ($head, $($tail,)+)
        where
            // La tête est compatible avec chaque accès suivant.
            $($head: Compatible<$tail>,)+
            // Les accès suivants sont aussi compatibles entre eux.
            ($($tail,)+): CompatibleTuple,
        {}

        impl_compatible_tuple!($($tail),+);
    };

    // Un accès seul ne peut pas entrer en conflit avec un autre.
    ($only:ident) => {
        impl<$only> CompatibleTuple for ($only,) {}
    };
}

impl_compatible_tuple!(A, B, C, D, E, F, G, H, I, J, K, L);

pub trait ValidAccess: sealed::ValidAccess
{
}
impl<I> sealed::ValidAccess for Read<I>
{
}
impl<I> sealed::ValidAccess for Write<I>
{
}

impl<I> ValidAccess for Read<I>
{
}
impl<I> ValidAccess for Write<I>
{
}

macro_rules! impl_valid_access {
    ($head:ident, $($tail:ident),+ $(,)?) => {
        impl<$head: ValidAccess, $($tail: ValidAccess),+> sealed::ValidAccess
            for ($head, $($tail,)+)
        where
            $($head: Compatible<$tail>,)+
            ($($tail,)+): ValidAccess,
        {}

        impl<$head: ValidAccess, $($tail: ValidAccess),+> ValidAccess
            for ($head, $($tail,)+)
        where
            // Vérifie chaque paire qui contient le premier accès.
            $($head: Compatible<$tail>,)+
            // Vérifie les paires restantes par récursion.
            ($($tail,)+): ValidAccess,
        {}

        impl_valid_access!($($tail),+);
    };

    ($only:ident) => {
        impl<$only: ValidAccess> sealed::ValidAccess for ($only,) {}
        impl<$only: ValidAccess> ValidAccess for ($only,) {}
    };
}

impl_valid_access!(A, B, C, D, E, F, G, H, I, J, K, L);
