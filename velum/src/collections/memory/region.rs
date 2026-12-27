//! Declarative half-open regions. No ownership, pointers or access rights.
use super::*;
use crate::validation::{Add, Const, Nat, Proposition};
use core::marker::PhantomData;

pub trait Region: sealed::Region
{
    type Offset: Quantity;
    type Size: CountQuantity;
    type Align: Nat;
    type End: Quantity<Unit = <Self::Offset as Quantity>::Unit>;
}

pub struct ByteRegion<O, S, A = Const<1>>(PhantomData<(O, S, A)>);
pub struct ElementRegion<O, S>(PhantomData<(O, S)>);

impl<O: Nat, S: Nat, A: Nat> sealed::Region for ByteRegion<O, S, A>
{
}

impl<O: Nat, S: Nat, A: Nat> Region for ByteRegion<O, S, A>
{
    type Offset = ByteOffset<O>;
    type Size = Bytes<S>;
    type Align = A;
    type End = ByteOffset<Add<O, S>>;
}
impl<O: Nat, S: Nat> sealed::Region for ElementRegion<O, S>
{
}

impl<O: Nat, S: Nat> Region for ElementRegion<O, S>
{
    type Offset = ElementOffset<O>;
    type Size = Elements<S>;
    type Align = Const<1>;
    type End = ElementOffset<Add<O, S>>;
}
pub trait Shift<N: Nat>: Region
{
    type Output: Region;
}

impl<O: Nat, S: Nat, A: Nat, N: Nat> Shift<N> for ByteRegion<O, S, A>
{
    type Output = ByteRegion<Add<O, N>, S, A>;
}
impl<O: Nat, S: Nat, N: Nat> Shift<N> for ElementRegion<O, S>
{
    type Output = ElementRegion<Add<O, N>, S>;
}
pub type RegionLayout<O, L> = ByteRegion<
    crate::validation::AlignUp<O, <L as MemoryLayout>::Align>,
    <L as MemoryLayout>::Size,
    <L as MemoryLayout>::Align,
>;
pub struct ValidOffset<O, A>(PhantomData<(O, A)>);
impl<O: BytePosition, A: Nat> Proposition for ValidOffset<O, A>
{
    const VALUE: bool = Aligned::<O, A>::VALUE;
}
pub struct ValidRegion<R>(PhantomData<R>);
impl<R: Region> Proposition for ValidRegion<R>
{
    const VALUE: bool =
    {
        let o = R::Offset::VALUE;
        let s = R::Size::VALUE;
        let a = R::Align::VALUE;
        if !a.is_power_of_two()
        {
            false
        }
        else
        {
            o % a == 0 && o.checked_add(s).is_some()
        }
    };
}
pub struct Contains<A, B>(PhantomData<(A, B)>);
pub struct Overlaps<A, B>(PhantomData<(A, B)>);
pub struct Disjoint<A, B>(PhantomData<(A, B)>);
impl<A: Region, B: Region> Proposition for Contains<A, B>
where
    B::Offset: Quantity<Unit = <A::Offset as Quantity>::Unit>,
{
    const VALUE: bool =
    {
        match (
            A::Offset::VALUE.checked_add(A::Size::VALUE),
            B::Offset::VALUE.checked_add(B::Size::VALUE),
        )
        {
            (Some(a), Some(b)) =>
            {
                ValidRegion::<A>::VALUE
                && ValidRegion::<B>::VALUE
                && A::Offset::VALUE
                <= B::Offset::VALUE
                && b
                <= a
            }
            _ => false,
        }
    };
}
impl<A: Region, B: Region> Proposition for Overlaps<A, B>
where
    B::Offset: Quantity<Unit = <A::Offset as Quantity>::Unit>,
{
    const VALUE: bool =
    {
        match (
            A::Offset::VALUE.checked_add(A::Size::VALUE),
            B::Offset::VALUE.checked_add(B::Size::VALUE),
        )
        {
            (Some(a), Some(b)) =>
            {
                ValidRegion::<A>::VALUE
                && ValidRegion::<B>::VALUE
                && A::Size::VALUE
                != 0
                && B::Size::VALUE
                != 0
                && A::Offset::VALUE
                < b
                && B::Offset::VALUE
                < a
            }
            _ => false,
        }
    };
}
impl<A: Region, B: Region> Proposition for Disjoint<A, B>
where
    B::Offset: Quantity<Unit = <A::Offset as Quantity>::Unit>,
{
    const VALUE: bool =
        ValidRegion::<A>::VALUE && ValidRegion::<B>::VALUE && !Overlaps::<A, B>::VALUE;
}
pub struct Within<R, B>(PhantomData<(R, B)>);
impl<R: Region, B: MemoryBudget> Proposition for Within<R, B>
where
    R::Size: Quantity<Unit = <B::Quantity as Quantity>::Unit>,
{
    const VALUE: bool =
    {
        match R::Offset::VALUE.checked_add(R::Size::VALUE)
        {
            Some(end) => ValidRegion::<R>::VALUE && end <= B::Quantity::VALUE,
            None      => false,
        }
    };
}
pub struct Partitionable<R, N>(PhantomData<(R, N)>);
impl<R: Region, N: Nat> Proposition for Partitionable<R, N>
{
    const VALUE: bool = if N::VALUE == 0
        || !R::Align::VALUE.is_power_of_two()
    {
        false
    }
    else
    {
        ValidRegion::<R>::VALUE
        && R::Size::VALUE
        % N::VALUE
        == 0
        && (R::Size::VALUE
        / N::VALUE)
        % R::Align::VALUE
        == 0
    };
}
