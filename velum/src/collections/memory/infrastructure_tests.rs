use super::*;
use crate::validation::{Const, Nat, Proof, Proposition};
#[test]
fn dimensions_and_budgets() {
    type C = Budget<Elements<Const<4096>>>;
    type R = Requirement<Elements<Const<1024>>>;
    type Rest = <C as Remaining<R>>::Output;
    assert_eq!(<Rest as MemoryBudget>::Quantity::VALUE, 3072);
    let _ = <C as Remaining<R>>::remaining();
    <R as FitsIn<C>>::verify();
    type Twice = <R as ScaleRequirement<Const<2>>>::Output;
    assert_eq!(<Twice as MemoryRequirement>::Quantity::VALUE, 2048);
    type Sum = <R as AddRequirement<R>>::Output;
    assert_eq!(<Sum as MemoryRequirement>::Quantity::VALUE, 2048);
    type Low = <R as MinRequirement<Twice>>::Output;
    type High = <R as MaxRequirement<Twice>>::Output;
    assert_eq!(<Low as MemoryRequirement>::Quantity::VALUE, 1024);
    assert_eq!(<High as MemoryRequirement>::Quantity::VALUE, 2048);
    type B = <C as ConvertBytes<u32>>::Output;
    assert_eq!(<B as MemoryBudget>::Quantity::VALUE, 16384);
    type Back = <B as ConvertExact<u32>>::Output;
    assert_eq!(<Back as MemoryBudget>::Quantity::VALUE, 4096);
    type Pos = <ByteOffset<Const<4>> as QAdd<Bytes<Const<8>>>>::Output;
    type Distance = <Pos as QSub<ByteOffset<Const<4>>>>::Output;
    assert_eq!(Pos::VALUE, 12);
    assert_eq!(Distance::VALUE, 8);
    let _: core::marker::PhantomData<Elements<Const<9>>> =
        core::marker::PhantomData::<<Elements<Const<1>> as Quantity>::Rebind<Const<9>>>;
    assert!(<Requirement<Bytes<Const<0>>> as FitsIn<Budget<Bytes<Const<0>>>>>::Condition::VALUE);
}
#[test]
fn alignments_and_layouts() {
    assert!(!ValidAlignment::<Const<0>>::VALUE);
    assert!(!ValidAlignment::<Const<3>>::VALUE);
    assert!(ValidAlignment::<Const<64>>::VALUE);
    assert!(!MultipleOf::<Const<0>, Const<0>>::VALUE);
    assert_eq!(PaddingFor::<Const<9>, Const<8>>::VALUE, 7);
    assert_eq!(AlignedOffset::<Const<9>, Const<8>>::VALUE, 16);
    assert!(Aligned::<ByteOffset<Const<16>>, Const<8>>::VALUE);
    assert!(ValidStride::<Const<0>, Const<8>>::VALUE);
    assert!(!ValidLayout::<AlignedLayout<TypeLayout<u32>, Const<0>>>::VALUE);
    assert!(!ValidLayout::<AlignedLayout<TypeLayout<u32>, Const<3>>>::VALUE);
    assert!(!ValidLayout::<AlignedLayout<TypeLayout<u32>, Const<1>>>::VALUE);
    type L = AlignedLayout<TypeLayout<u8>, Const<16>>;
    assert_eq!(<L as MemoryLayout>::Size::VALUE, 1);
    assert_eq!(<L as MemoryLayout>::Stride::VALUE, 16);
    assert_eq!(<L as MemoryLayout>::Occupied::VALUE, 16);
    L::validate();
    assert!(ValidLayout::<ArrayLayout<(), Const<{ usize::MAX }>>>::VALUE);
    assert!(ValidLayout::<ArrayLayout<u32, Const<0>>>::VALUE);
    assert!(!ValidLayout::<ArrayLayout<u8, Const<{ isize::MAX as usize + 1 }>>>::VALUE);
}
#[test]
fn regions_and_guarded_predicates() {
    type A = ByteRegion<Const<0>, Const<8>, Const<4>>;
    type B = ByteRegion<Const<8>, Const<8>, Const<4>>;
    type C = ByteRegion<Const<4>, Const<8>, Const<4>>;
    type Empty = ByteRegion<Const<4>, Const<0>>;
    assert!(Disjoint::<A, B>::VALUE);
    assert!(!Overlaps::<A, B>::VALUE);
    assert!(Overlaps::<A, C>::VALUE);
    assert!(!Disjoint::<A, C>::VALUE);
    assert!(!Overlaps::<A, Empty>::VALUE);
    assert!(Disjoint::<A, Empty>::VALUE);
    assert!(Contains::<A, Empty>::VALUE);
    assert!(Within::<B, Budget<Bytes<Const<16>>>>::VALUE);
    assert!(!Within::<B, Budget<Bytes<Const<15>>>>::VALUE);
    assert!(!ValidRegion::<ByteRegion<Const<3>, Const<1>, Const<4>>>::VALUE);
    assert!(!ValidRegion::<ByteRegion<Const<0>, Const<1>, Const<0>>>::VALUE);
    assert!(!ValidRegion::<ByteRegion<Const<{ usize::MAX }>, Const<1>>>::VALUE);
    assert!(!Partitionable::<A, Const<0>>::VALUE);
    assert!(Partitionable::<A, Const<2>>::VALUE);
    assert_eq!(
        <RegionLayout<Const<1>, TypeLayout<u32>> as Region>::Offset::VALUE,
        4
    );
    assert_eq!(<<B as Shift<Const<4>>>::Output as Region>::End::VALUE, 20);
}
type Small = Requirement<Elements<Const<512>>>;
type Medium = Requirement<Elements<Const<1024>>>;
type Large = Requirement<Elements<Const<2048>>>;
pub type Frame = Sequential<Concurrent<Medium, Small>, Large>;
#[test]
fn plan_algebra() {
    assert_eq!(<Frame as MemoryRequirement>::Quantity::VALUE, 2048);
    assert_eq!(
        <Either<Medium, Large> as MemoryRequirement>::Quantity::VALUE,
        2048
    );
    assert_eq!(
        <RepeatSequential<Medium, Const<5>> as MemoryRequirement>::Quantity::VALUE,
        1024
    );
    assert_eq!(
        <RepeatSequential<Medium, Const<0>> as MemoryRequirement>::Quantity::VALUE,
        0
    );
    assert_eq!(
        <RepeatConcurrent<Medium, Const<5>> as MemoryRequirement>::Quantity::VALUE,
        5120
    );
    assert_eq!(
        <RepeatConcurrent<Medium, Const<0>> as MemoryRequirement>::Quantity::VALUE,
        0
    );
    let _ = <Frame as ValidatePlan<Budget<Elements<Const<2048>>>>>::validate_plan();
    assert!(!PlanValid::<Frame, Budget<Elements<Const<2047>>>>::VALUE);
}
#[test]
fn byte_plan_padding_and_regions() {
    type A = LayoutPlan<TypeLayout<u8>>;
    type B = LayoutPlan<TypeLayout<u32>>;
    type P = Concurrent<A, B>;
    assert_eq!(SecondOffset::<A, B>::VALUE, 4);
    assert_eq!(<P as MemoryRequirement>::Quantity::VALUE, 8);
    PlanLayout::<P>::validate();
    let _ = <P as ValidatePlan<Budget<Bytes<Const<8>>>>>::validate_plan();
    type High = LayoutPlan<AlignedLayout<TypeLayout<u8>, Const<16>>>;
    type Wider = LayoutPlan<ArrayLayout<u64, Const<3>>>;
    type Reuse = Sequential<High, Wider>;
    assert_eq!(<Reuse as MemoryRequirement>::Quantity::VALUE, 32);
    assert!(!PlanValid::<Reuse, Budget<Bytes<Const<24>>>>::VALUE);
    type Bad = RegionPair<ByteRegion<Const<0>, Const<8>>, ByteRegion<Const<4>, Const<8>>>;
    assert!(!PlanValid::<Bad, Budget<Bytes<Const<16>>>>::VALUE);
    type Good = RegionPair<ByteRegion<Const<0>, Const<8>>, ByteRegion<Const<8>, Const<8>>>;
    let _ = <Good as ValidatePlan<Budget<Bytes<Const<16>>>>>::validate_plan();
    let _ = Proof::<ValidLayout<PlanLayout<Good>>>::verify();
}
