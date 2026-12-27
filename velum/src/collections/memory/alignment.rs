//! Allocation alignments are nonzero powers of two. This declares requirements,
//! never a guarantee about an address supplied by a storage backend.
use super::*;
use crate::validation::{AlignUp, Const, Max, Nat, Proposition, Sub};
use core::marker::PhantomData;

pub type NaturalAlignment<T> = Alignment<AlignOf<T>>;
pub type CombinedAlignment<A, B> = Alignment<Combined<A, B>>;
pub type AlignedOffset<O, A> = ByteOffset<AlignUp<O, AllocationAlignment<A>>>;
pub type PaddingFor<O, A> = Bytes<Sub<AlignUp<O, AllocationAlignment<A>>, O>>;

pub struct NonZero<N>(PhantomData<N>);
pub struct PowerOfTwo<N>(PhantomData<N>);
pub struct ValidAlignment<N>(PhantomData<N>);
pub struct MultipleOf<N, A>(PhantomData<(N, A)>);
pub struct Aligned<Q, A>(PhantomData<(Q, A)>);

impl<N: Nat> Proposition for NonZero<N>
{
    const VALUE: bool = N::VALUE != 0;
}
impl<N: Nat> Proposition for PowerOfTwo<N>
{
    const VALUE: bool = N::VALUE.is_power_of_two();
}
impl<N: Nat> Proposition for ValidAlignment<N>
{
    const VALUE: bool = N::VALUE.is_power_of_two();
}
impl<N: Nat, A: Nat> Proposition for MultipleOf<N, A>
{
    const VALUE: bool = if A::VALUE == 0
    {
        false
    }
    else
    {
        N::VALUE % A::VALUE == 0
    };
}
/// Only byte sizes and byte offsets have a byte alignment.
pub trait BytePosition: Quantity + sealed::BytePosition
{
}
impl<N: Nat> sealed::BytePosition for Bytes<N>
{
}
impl<N: Nat> BytePosition for Bytes<N>
{
}
impl<N: Nat> sealed::BytePosition for ByteOffset<N>
{
}
impl<N: Nat> BytePosition for ByteOffset<N>
{
}
impl<Q: BytePosition, A: Nat> Proposition for Aligned<Q, A>
{
    const VALUE: bool = if !A::VALUE.is_power_of_two()
    {
        false
    }
    else
    {
        Q::VALUE % A::VALUE == 0
    };
}
/// Checks stride alignment. Layout constructors additionally determine whether
/// zero stride is appropriate for their element or block type.
pub struct ValidStride<S, A>(PhantomData<(S, A)>);
impl<S: Nat, A: Nat> Proposition for ValidStride<S, A>
{
    const VALUE: bool = if !A::VALUE.is_power_of_two()
    {
        false
    }
    else
    {
        S::VALUE % A::VALUE == 0
    };
}
pub type UnitAlignment = Const<1>;

/// Checked allocation-alignment expression.
pub struct AllocationAlignment<A>(PhantomData<A>);
impl<A: Nat> Nat for AllocationAlignment<A>
{
    const VALUE: usize =
    {
        assert!(A::VALUE.is_power_of_two(), "Invalid allocation alignment");
        A::VALUE
    };
}
pub struct Combined<A, B>(PhantomData<(A, B)>);
impl<A: Nat, B: Nat> Nat for Combined<A, B>
{
    const VALUE: usize =
    {
        let _ = AllocationAlignment::<A>::VALUE;
        let _ = AllocationAlignment::<B>::VALUE;
        Max::<A, B>::VALUE
    };
}
pub type AlignedDownOffset<O, A> =
    ByteOffset<crate::validation::AlignDown<O, AllocationAlignment<A>>>;
