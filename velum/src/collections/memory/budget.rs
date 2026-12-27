//! Limits and needs are declarations, not ownership or consumption tokens.
use super::*;
use crate::validation::{Le, Nat, Proof, Proposition, Sub};
use core::marker::PhantomData;
pub trait CountQuantity: Quantity<Unit: CountUnit> + sealed::Count
{
}
pub trait CountUnit
{
    type Valid<N: Nat, A: Nat>: Proposition;
}
pub struct ByteAllocation<N, A>(PhantomData<(N, A)>);
pub struct ElementAllocation<N, A>(PhantomData<(N, A)>);
impl<N: Nat, A: Nat> Proposition for ByteAllocation<N, A>
{
    const VALUE: bool = core::alloc::Layout::from_size_align(N::VALUE, A::VALUE).is_ok();
}
impl<N: Nat, A: Nat> Proposition for ElementAllocation<N, A>
{
    const VALUE: bool =
    {
        let _ = N::VALUE;
        A::VALUE == 1
    };
}
impl CountUnit for ByteUnit
{
    type Valid<N: Nat, A: Nat> = ByteAllocation<N, A>;
}
impl CountUnit for ElementUnit
{
    type Valid<N: Nat, A: Nat> = ElementAllocation<N, A>;
}
impl<N: Nat> sealed::Count for Bytes<N>
{
}
impl<N: Nat> CountQuantity for Bytes<N>
{
}
impl<N: Nat> sealed::Count for Elements<N>
{
}
impl<N: Nat> CountQuantity for Elements<N>
{
}
pub struct Budget<Q: CountQuantity>(PhantomData<Q>);
pub struct Requirement<Q: CountQuantity>(PhantomData<Q>);
pub trait MemoryBudget: sealed::Budget
{
    type Quantity: CountQuantity;
}
pub trait MemoryRequirement: sealed::Requirement
{
    type Quantity: CountQuantity;
}
impl<Q: CountQuantity> sealed::Budget for Budget<Q>
{
}
impl<Q: CountQuantity> MemoryBudget for Budget<Q>
{
    type Quantity = Q;
}
impl<Q: CountQuantity> sealed::Requirement for Requirement<Q>
{
}
impl<Q: CountQuantity> MemoryRequirement for Requirement<Q>
{
    type Quantity = Q;
}
impl<Q: CountQuantity> Budget<Q>
{
    pub const fn new() -> Self
    {
        const
        {
            let _ = Q::VALUE;
        }
        Self(PhantomData)
    }
}
impl<Q: CountQuantity> Requirement<Q>
{
    pub const fn new() -> Self
    {
        const
        {
            let _ = Q::VALUE;
        }
        Self(PhantomData)
    }
}
pub trait FitsIn<B: MemoryBudget>: MemoryRequirement
{
    type Condition: Proposition;
    fn verify()
    {
        let _ = Proof::<Self::Condition>::verify();
    }
}
impl<R: MemoryRequirement, B: CountQuantity> FitsIn<Budget<B>> for R
where
    R::Quantity: Quantity<Unit = B::Unit>,
{
    type Condition = Le<<R::Quantity as Quantity>::Magnitude, B::Magnitude>;
}
pub trait Remaining<R: MemoryRequirement>: MemoryBudget
{
    type Output: MemoryBudget;
    fn remaining() -> Self::Output;
}
impl<B: CountQuantity, R: MemoryRequirement> Remaining<R> for Budget<B>
where
    R::Quantity: Quantity<Unit = B::Unit>,
    B::Rebind<Sub<B::Magnitude, <R::Quantity as Quantity>::Magnitude>>: CountQuantity,
{
    type Output = Budget<B::Rebind<Sub<B::Magnitude, <R::Quantity as Quantity>::Magnitude>>>;
    fn remaining() -> Self::Output
    {
        Self::Output::new()
    }
}
pub trait AddRequirement<R: MemoryRequirement>: MemoryRequirement
{
    type Output: MemoryRequirement;
}
pub trait MinRequirement<R: MemoryRequirement>: MemoryRequirement
{
    type Output: MemoryRequirement;
}
pub trait MaxRequirement<R: MemoryRequirement>: MemoryRequirement
{
    type Output: MemoryRequirement;
}
pub trait ScaleRequirement<N: Nat>: MemoryRequirement
{
    type Output: MemoryRequirement;
}
macro_rules! binary {
    ($tr:ident,$op:ident) => {
        impl<L: MemoryRequirement, R: MemoryRequirement> $tr<R> for L
        where
            L::Quantity: $op<R::Quantity>,
            <L::Quantity as $op<R::Quantity>>::Output: CountQuantity,
        {
            type Output = Requirement<<L::Quantity as $op<R::Quantity>>::Output>;
        }
    };
}
binary!(AddRequirement, QAdd);
binary!(MinRequirement, QMin);
binary!(MaxRequirement, QMax);
impl<R: MemoryRequirement, N: Nat> ScaleRequirement<N> for R
where
    R::Quantity: Scale<N>,
    <R::Quantity as Scale<N>>::Output: CountQuantity,
{
    type Output = Requirement<<R::Quantity as Scale<N>>::Output>;
}
/// Conversion policies for limits and needs are explicit, just as for quantities.
pub trait ConvertBytes<T>
{
    type Output;
    fn convert_bytes() -> Self::Output;
}
pub trait ConvertFloor<T>
{
    type Output;
    fn convert_floor() -> Self::Output;
}
pub trait ConvertCeil<T>
{
    type Output;
    fn convert_ceil() -> Self::Output;
}
pub trait ConvertExact<T>
{
    type Output;
    fn convert_exact() -> Self::Output;
}
macro_rules! conversion {
    ($wrapper:ident,$tr:ident,$qtytr:ident,$fun:ident) => {
        impl<Q: CountQuantity + $qtytr<T>, T> $tr<T> for $wrapper<Q>
        where
            Q::Output: CountQuantity,
        {
            type Output = $wrapper<Q::Output>;
            fn $fun() -> Self::Output {
                Self::Output::new()
            }
        }
    };
}
macro_rules! conversions {
    ($w:ident) => {
        conversion!($w, ConvertBytes, ToBytes, convert_bytes);
        conversion!($w, ConvertFloor, ToElementsFloor, convert_floor);
        conversion!($w, ConvertCeil, ToElementsCeil, convert_ceil);
        conversion!($w, ConvertExact, ToElementsExact, convert_exact);
    };
}
conversions!(Budget);
conversions!(Requirement);
