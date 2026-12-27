use core::marker::PhantomData;

use super::{False, Proposition, True};

pub struct Not<A>(PhantomData<A>);
pub struct And<A, B>(PhantomData<(A, B)>);
pub struct Or<A, B>(PhantomData<(A, B)>);
pub struct Xor<A, B>(PhantomData<(A, B)>);
/// Logical implication: A implies B.
pub struct Implies<A, B>(PhantomData<(A, B)>);
/// Logical equivalence: A if and only if B.
pub struct If<A, B>(PhantomData<(A, B)>);

impl<A: Proposition> Proposition for Not<A>
{
    const VALUE: bool = if A::VALUE
    {
        False::VALUE
    }
    else
    {
        True::VALUE
    };
}

impl<A: Proposition, B: Proposition> Proposition for And<A, B>
{
    const VALUE: bool = if A::VALUE
        && B::VALUE
    {
        True::VALUE
    }
    else
    {
        False::VALUE
    };
}

impl<A: Proposition, B: Proposition> Proposition for Or<A, B>
{
    const VALUE: bool = if A::VALUE
        || B::VALUE
    {
        True::VALUE
    }
    else
    {
        False::VALUE
    };
}

impl<A: Proposition, B: Proposition> Proposition for Xor<A, B>
{
    const VALUE: bool = if A::VALUE != B::VALUE
    {
        True::VALUE
    }
    else
    {
        False::VALUE
    };
}

impl<A: Proposition, B: Proposition> Proposition for Implies<A, B>
{
    const VALUE: bool = if !A::VALUE
        || B::VALUE
    {
        True::VALUE
    }
    else
    {
        False::VALUE
    };
}

impl<A: Proposition, B: Proposition> Proposition for If<A, B>
{
    const VALUE: bool = if A::VALUE == B::VALUE
    {
        True::VALUE
    }
    else
    {
        False::VALUE
    };
}
