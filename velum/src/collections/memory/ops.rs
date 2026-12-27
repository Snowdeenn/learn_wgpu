//! Symbolic dimensional operations. Offsets are positions, not counts.
use super::*;
use crate::validation::{Add, Div, Le, Max, Min, Mul, Nat, Proposition, Sub};
use core::marker::PhantomData;
pub trait QAdd<R: Quantity>: Quantity
{
    type Output: Quantity;
}
pub trait QSub<R: Quantity>: Quantity
{
    type Output: Quantity;
}
pub trait QMin<R: Quantity>: Quantity
{
    type Output: Quantity<Unit = Self::Unit>;
}
pub trait QMax<R: Quantity>: Quantity
{
    type Output: Quantity<Unit = Self::Unit>;
}
pub trait Scale<N: Nat>: Quantity
{
    type Output: Quantity<Unit = Self::Unit>;
}
pub trait Divide<N: Nat>: Quantity
{
    type Output: Quantity<Unit = Self::Unit>;
}
pub trait Compare<R: Quantity<Unit = Self::Unit>>: Quantity
{
    type Condition: Proposition;
}
impl<Q: Quantity, R: Quantity<Unit = Q::Unit>> Compare<R> for Q
{
    type Condition = Le<Q::Magnitude, R::Magnitude>;
}
macro_rules! counts {
    ($q:ident) => {
        impl<A: Nat, B: Nat> QAdd<$q<B>> for $q<A> {
            type Output = Self::Rebind<Add<A, B>>;
        }
        impl<A: Nat, B: Nat> QSub<$q<B>> for $q<A> {
            type Output = Self::Rebind<Sub<A, B>>;
        }
        impl<A: Nat, N: Nat> Scale<N> for $q<A> {
            type Output = Self::Rebind<Mul<A, N>>;
        }
        impl<A: Nat, N: Nat> Divide<N> for $q<A> {
            type Output = Self::Rebind<Div<A, N>>;
        }
    };
}
counts!(Bytes);
counts!(Elements);
macro_rules! ordered {
    ($q:ident) => {
        impl<A: Nat, B: Nat> QMin<$q<B>> for $q<A> {
            type Output = Self::Rebind<Min<A, B>>;
        }
        impl<A: Nat, B: Nat> QMax<$q<B>> for $q<A> {
            type Output = Self::Rebind<Max<A, B>>;
        }
    };
}
ordered!(Bytes);
ordered!(Elements);
ordered!(ByteOffset);
ordered!(ElementOffset);
macro_rules! offsets {
    ($offset:ident,$size:ident) => {
        impl<A: Nat, B: Nat> QAdd<$size<B>> for $offset<A> {
            type Output = $offset<Add<A, B>>;
        }
        impl<A: Nat, B: Nat> QSub<$size<B>> for $offset<A> {
            type Output = $offset<Sub<A, B>>;
        }
        impl<A: Nat, B: Nat> QSub<$offset<B>> for $offset<A> {
            type Output = $size<Sub<A, B>>;
        }
    };
}
offsets!(ByteOffset, Bytes);
offsets!(ElementOffset, Elements);
/// Select zero without evaluating an unused repeated magnitude.
pub struct IfNonZero<N, A>(PhantomData<(N, A)>);
impl<N: Nat, A: Nat> Nat for IfNonZero<N, A>
{
    const VALUE: usize = if N::VALUE == 0
    {
        0
    }
    else
    {
        A::VALUE
    };
}
