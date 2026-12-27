use core::marker::PhantomData;

use super::super::arithmetic::Nat;
use super::{False, Proposition, True};

pub struct Eq<A, B>(PhantomData<(A, B)>);
pub struct Ne<A, B>(PhantomData<(A, B)>);
pub struct Lt<A, B>(PhantomData<(A, B)>);
pub struct Le<A, B>(PhantomData<(A, B)>);
pub struct Gt<A, B>(PhantomData<(A, B)>);
pub struct Ge<A, B>(PhantomData<(A, B)>);

impl<A: Nat, B: Nat> Proposition for Eq<A, B>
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

impl<A: Nat, B: Nat> Proposition for Ne<A, B>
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

impl<A: Nat, B: Nat> Proposition for Lt<A, B>
{
    const VALUE: bool = if A::VALUE < B::VALUE
    {
        True::VALUE
    }
    else
    {
        False::VALUE
    };
}

impl<A: Nat, B: Nat> Proposition for Le<A, B>
{
    const VALUE: bool = if A::VALUE <= B::VALUE
    {
        True::VALUE
    }
    else
    {
        False::VALUE
    };
}

impl<A: Nat, B: Nat> Proposition for Gt<A, B>
{
    const VALUE: bool = if A::VALUE > B::VALUE
    {
        True::VALUE
    }
    else
    {
        False::VALUE
    };
}

impl<A: Nat, B: Nat> Proposition for Ge<A, B>
{
    const VALUE: bool = if A::VALUE >= B::VALUE
    {
        True::VALUE
    }
    else
    {
        False::VALUE
    };
}
