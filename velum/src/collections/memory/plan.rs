//! Lifetime algebra is declarative: Sequential/Either permit complete reuse;
//! Concurrent means coexistence, not threads. No borrow or execution rights.
use super::*;
use crate::validation::{Add, AlignUp, Const, Max, Mul, Nat, Proof, Proposition};
use core::marker::PhantomData;
pub trait MemoryPlan: MemoryRequirement + sealed::Plan
{
    type Align: Nat;
    type Regions;
    const VALID: bool;
}
pub struct Sequential<A, B>(PhantomData<(A, B)>);
pub struct Either<A, B>(PhantomData<(A, B)>);
pub struct Concurrent<A, B>(PhantomData<(A, B)>);
pub struct RepeatSequential<A, N>(PhantomData<(A, N)>);
pub struct RepeatConcurrent<A, N>(PhantomData<(A, N)>);
pub type Empty = Requirement<Elements<Const<0>>>;
pub type EmptyBytes = Requirement<Bytes<Const<0>>>;
pub struct LayoutPlan<L>(PhantomData<L>);
/// Region trees preserve the declared structure without constructing values.
pub struct Reused<A, B>(PhantomData<(A, B)>);
pub struct Placed<A, O>(PhantomData<(A, O)>);
pub struct Repeated<A, N, S>(PhantomData<(A, N, S)>);
pub type Magnitude<P> = <<P as MemoryRequirement>::Quantity as Quantity>::Magnitude;
pub type Peak<A, B> = AlignUp<
    Max<Magnitude<A>, Magnitude<B>>,
    Max<<A as MemoryPlan>::Align, <B as MemoryPlan>::Align>,
>;
pub type SecondOffset<A, B> = AlignUp<Magnitude<A>, <B as MemoryPlan>::Align>;
pub type Joined<A, B> = Add<SecondOffset<A, B>, Magnitude<B>>;
pub type PlanStride<P> = AlignUp<Magnitude<P>, <P as MemoryPlan>::Align>;
impl<Q: CountQuantity> sealed::Plan for Requirement<Q>
{
}
impl<Q: CountQuantity> MemoryPlan for Requirement<Q>
{
    type Align = Const<1>;
    type Regions = Q;
    const VALID: bool = true;
}
macro_rules! reusable {($p:ident)=>{
impl<A:MemoryPlan,B:MemoryPlan> sealed::Requirement for $p<A,B> where B::Quantity:Quantity<Unit=<A::Quantity as Quantity>::Unit>, <A::Quantity as Quantity>::Rebind<Peak<A,B>>:CountQuantity{}
impl<A:MemoryPlan,B:MemoryPlan> MemoryRequirement for $p<A,B> where B::Quantity:Quantity<Unit=<A::Quantity as Quantity>::Unit>, <A::Quantity as Quantity>::Rebind<Peak<A,B>>:CountQuantity {type Quantity=<A::Quantity as Quantity>::Rebind<Peak<A,B>>;}
impl<A:MemoryPlan,B:MemoryPlan> sealed::Plan for $p<A,B> where Self:MemoryRequirement{}
impl<A:MemoryPlan,B:MemoryPlan> MemoryPlan for $p<A,B> where Self:MemoryRequirement {
 type Align=Max<A::Align,B::Align>;type Regions=Reused<A::Regions,B::Regions>;const VALID:bool=A::VALID && B::VALID;
}};}
reusable!(Sequential);
reusable!(Either);
impl<A: MemoryPlan, B: MemoryPlan> sealed::Requirement for Concurrent<A, B>
where
    B::Quantity: Quantity<Unit = <A::Quantity as Quantity>::Unit>,
    <A::Quantity as Quantity>::Rebind<Joined<A, B>>: CountQuantity,
{
}
impl<A: MemoryPlan, B: MemoryPlan> MemoryRequirement for Concurrent<A, B>
where
    B::Quantity: Quantity<Unit = <A::Quantity as Quantity>::Unit>,
    <A::Quantity as Quantity>::Rebind<Joined<A, B>>: CountQuantity,
{
    type Quantity = <A::Quantity as Quantity>::Rebind<Joined<A, B>>;
}
impl<A: MemoryPlan, B: MemoryPlan> sealed::Plan for Concurrent<A, B> where Self: MemoryRequirement
{
}
impl<A: MemoryPlan, B: MemoryPlan> MemoryPlan for Concurrent<A, B>
where
    Self: MemoryRequirement,
{
    type Align = Max<A::Align, B::Align>;
    type Regions = (A::Regions, Placed<B::Regions, SecondOffset<A, B>>);
    const VALID: bool = A::VALID && B::VALID;
}
macro_rules! repeated {
    ($p:ident,$size:ty) => {
        impl<A: MemoryPlan, N: Nat> sealed::Requirement for $p<A, N> where
            <A::Quantity as Quantity>::Rebind<$size>: CountQuantity
        {
        }
        impl<A: MemoryPlan, N: Nat> MemoryRequirement for $p<A, N>
        where
            <A::Quantity as Quantity>::Rebind<$size>: CountQuantity,
        {
            type Quantity = <A::Quantity as Quantity>::Rebind<$size>;
        }
        impl<A: MemoryPlan, N: Nat> sealed::Plan for $p<A, N> where Self: MemoryRequirement {}
        impl<A: MemoryPlan, N: Nat> MemoryPlan for $p<A, N>
        where
            Self: MemoryRequirement,
        {
            type Align = A::Align;
            type Regions = Repeated<A::Regions, N, PlanStride<A>>;
            const VALID: bool = A::VALID;
        }
    };
}
repeated!(RepeatSequential,IfNonZero<N,Magnitude<A>>);
repeated!(RepeatConcurrent, Mul<PlanStride<A>, N>);
impl<L: MemoryLayout> sealed::Requirement for LayoutPlan<L>
{
}
impl<L: MemoryLayout> MemoryRequirement for LayoutPlan<L>
{
    type Quantity = Bytes<L::Occupied>;
}
impl<L: MemoryLayout> sealed::Plan for LayoutPlan<L>
{
}
impl<L: MemoryLayout> MemoryPlan for LayoutPlan<L>
{
    type Align = L::Align;
    type Regions = RegionLayout<Const<0>, L>;
    const VALID: bool = L::VALID;
}
/// A CPU layout is meaningful directly only for byte plans.
pub struct PlanLayout<P>(PhantomData<P>);
impl<P: MemoryPlan> sealed::Layout for PlanLayout<P> where P::Quantity: Quantity<Unit = ByteUnit>
{
}
impl<P: MemoryPlan> MemoryLayout for PlanLayout<P>
where
    P::Quantity: Quantity<Unit = ByteUnit>,
{
    type Size = Magnitude<P>;
    type Align = P::Align;
    type Stride = PlanStride<P>;
    type Count = Const<1>;
    type Occupied = Self::Stride;
    const VALID: bool = P::VALID
                        && core::alloc::Layout::from_size_align(Self::Size::VALUE, Self::Align::VALUE).is_ok();
}
pub type HomogeneousLayout<T, P> = ArrayLayout<T, Magnitude<P>>;
/// Explicit region pairs coexist; their disjointness is mandatory.
pub struct RegionPair<A, B>(PhantomData<(A, B)>);
impl<A: Region, B: Region> sealed::Requirement for RegionPair<A, B>
where
    B::Offset: Quantity<Unit = <A::Offset as Quantity>::Unit>,
    A::Size: Quantity<Unit = <B::Size as Quantity>::Unit>,
    <A::Size as Quantity>::Rebind<
        Max<<A::End as Quantity>::Magnitude, <B::End as Quantity>::Magnitude>,
    >: CountQuantity,
{
}
impl<A: Region, B: Region> MemoryRequirement for RegionPair<A, B>
where
    B::Offset: Quantity<Unit = <A::Offset as Quantity>::Unit>,
    A::Size: Quantity<Unit = <B::Size as Quantity>::Unit>,
    <A::Size as Quantity>::Rebind<
        Max<<A::End as Quantity>::Magnitude, <B::End as Quantity>::Magnitude>,
    >: CountQuantity,
{
    type Quantity = <A::Size as Quantity>::Rebind<
        Max<<A::End as Quantity>::Magnitude, <B::End as Quantity>::Magnitude>,
    >;
}
impl<A: Region, B: Region> sealed::Plan for RegionPair<A, B> where Self: MemoryRequirement
{
}
impl<A: Region, B: Region> MemoryPlan for RegionPair<A, B>
where
    Self: MemoryRequirement,
    B::Offset: Quantity<Unit = <A::Offset as Quantity>::Unit>,
{
    type Align = Max<A::Align, B::Align>;
    type Regions = (A, B);
    const VALID: bool = Disjoint::<A, B>::VALUE;
}
pub struct PlanValid<P, B>(PhantomData<(P, B)>);
impl<P: MemoryPlan, B: MemoryBudget> Proposition for PlanValid<P, B>
where
    P::Quantity: Quantity<Unit = <B::Quantity as Quantity>::Unit>,
{
    const VALUE:bool=P::VALID
                     && < < <P::Quantity as Quantity>::Unit as CountUnit>::Valid<PlanStride<P>,P::Align> as Proposition>::VALUE
                     && PlanStride::<P>::VALUE
                     <= B::Quantity::VALUE;
}
/// A checked token is tied to exactly this plan and this budget.
pub struct ValidatedPlan<P: MemoryPlan, B: MemoryBudget>(PhantomData<(P, B)>);
pub trait ValidatePlan<B: MemoryBudget>: MemoryPlan
{
    fn validate_plan() -> ValidatedPlan<Self, B>
    where
        Self: Sized;
}
impl<P: MemoryPlan, B: MemoryBudget> ValidatePlan<B> for P
where
    P::Quantity: Quantity<Unit = <B::Quantity as Quantity>::Unit>,
{
    fn validate_plan() -> ValidatedPlan<Self, B>
    {
        let _ = Proof::<PlanValid<P, B>>::verify();
        const
        {
            let _ = P::Quantity::VALUE;
            let _ = B::Quantity::VALUE;
        }
        ValidatedPlan(PhantomData)
    }
}
