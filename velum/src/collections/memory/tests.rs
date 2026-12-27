use core::{marker::PhantomData, mem};

use crate::validation::{Add, CeilDiv, Const, Div, Mul, Nat};

use super::*;

fn same_type<T>(_: PhantomData<T>, _: PhantomData<T>)
{
}

#[test]
fn quantities_preserve_units_and_magnitudes()
{
    fn check<Q: Quantity<Unit = U, Magnitude = Const<7>>, U>()
    {
        assert_eq!(Q::VALUE, 7);
        assert_eq!(mem::size_of::<Q>(), 0);
    }
    check::<Bytes<Const<7>>, ByteUnit>();
    check::<Elements<Const<7>>, ElementUnit>();
    check::<Alignment<Const<7>>, AlignmentUnit>();
    check::<ByteOffset<Const<7>>, ByteOffsetUnit>();
    check::<ElementOffset<Const<7>>, ElementOffsetUnit>();
    same_type(
        PhantomData::<Element<Const<7>>>,
        PhantomData::<Elements<Const<7>>>,
    );
}

#[test]
fn type_layout_expressions_compose_with_arithmetic()
{
    #[repr(C)]
    struct Padded
    {
        small: u8,
        large: u32,
    }
    #[repr(align(64))]
    struct AlignedZst;

    assert_eq!(SizeOf::<Padded>::VALUE, mem::size_of::<Padded>());
    assert_eq!(AlignOf::<Padded>::VALUE, mem::align_of::<Padded>());
    assert_eq!(SizeOf::<AlignedZst>::VALUE, 0);
    assert_eq!(AlignOf::<AlignedZst>::VALUE, 64);
    assert_eq!(SizeOf::<[u32; 4]>::VALUE, 16);
    assert_eq!(Add::<SizeOf<u32>, AlignOf<AlignedZst>>::VALUE, 68);
}

#[test]
fn conversion_outputs_retain_the_symbolic_expression()
{
    fn check<N: Nat, T>()
    {
        same_type(
            PhantomData::<<Elements<N> as ToBytes<T>>::Output>,
            PhantomData::<Bytes<Mul<N, SizeOf<T>>>>,
        );
        same_type(
            PhantomData::<<Bytes<N> as ToElementsFloor<T>>::Output>,
            PhantomData::<Elements<Div<N, SizeOf<T>>>>,
        );
        same_type(
            PhantomData::<<Bytes<N> as ToElementsCeil<T>>::Output>,
            PhantomData::<Elements<CeilDiv<N, SizeOf<T>>>>,
        );
        same_type(
            PhantomData::<<Bytes<N> as ToElementsExact<T>>::Output>,
            PhantomData::<Elements<ExactDiv<N, SizeOf<T>>>>,
        );
    }
    check::<Const<1024>, u32>();
    // Type transformation itself deliberately permits unevaluated invalid terms.
    check::<Add<Const<
    {
        usize::MAX
    }>, Const<1>>, ()>();
}

#[test]
fn element_to_byte_conversion_is_a_checked_zero_sized_value()
{
    type Output = <Elements<Const<1024>> as ToBytes<u32>>::Output;
    const VALUE:    usize  = Output::VALUE;
    const QUANTITY: Output = Output::new();
    let result: Output = <Elements<Const<1024>> as ToBytes<u32>>::to_bytes();
    assert_eq!(VALUE, 4096);
    assert_eq!(mem::size_of_val(&result), 0);
    assert_eq!(mem::size_of_val(&QUANTITY), 0);
    assert_eq!(
        <Elements<Const<{ usize::MAX }>> as ToBytes<u8>>::Output::VALUE,
        usize::MAX
    );
}

#[test]
fn floor_ceil_and_exact_conversions_have_distinct_rounding()
{
    type Floor = <Bytes<Const<7>> as ToElementsFloor<u32>>::Output;
    type Ceil = <Bytes<Const<7>> as ToElementsCeil<u32>>::Output;
    type Exact = <Bytes<Const<8>> as ToElementsExact<u32>>::Output;
    assert_eq!(Floor::VALUE, 1);
    assert_eq!(Ceil::VALUE, 2);
    assert_eq!(Exact::VALUE, 2);
    assert_eq!(<Bytes<Const<3>> as ToElementsFloor<u32>>::Output::VALUE, 0);
    assert_eq!(<Bytes<Const<3>> as ToElementsCeil<u32>>::Output::VALUE, 1);
    assert_eq!(<Bytes<Const<8>> as ToElementsFloor<u32>>::Output::VALUE, 2);
    assert_eq!(<Bytes<Const<8>> as ToElementsCeil<u32>>::Output::VALUE, 2);
    let _: Floor = <Bytes<Const<7>> as ToElementsFloor<u32>>::to_elements_floor();
    let _: Ceil  = <Bytes<Const<7>> as ToElementsCeil<u32>>::to_elements_ceil();
    let _: Exact = <Bytes<Const<8>> as ToElementsExact<u32>>::to_elements_exact();
}

#[test]
fn ceiling_conversion_does_not_overflow_at_usize_max()
{
    type Floor = <Bytes<Const<
    {
        usize::MAX
    }>> as ToElementsFloor<u16>>::Output;
    type Ceil = <Bytes<Const<
    {
        usize::MAX
    }>> as ToElementsCeil<u16>>::Output;
    assert_eq!(Floor::VALUE, usize::MAX / 2);
    assert_eq!(Ceil::VALUE, usize::MAX / 2 + 1);
    let _: Ceil = <Bytes<Const<
    {
        usize::MAX
    }>> as ToElementsCeil<u16>>::to_elements_ceil();
}

#[test]
fn zero_counts_and_element_zsts_are_supported()
{
    assert_eq!(<Elements<Const<0>> as ToBytes<u32>>::Output::VALUE, 0);
    assert_eq!(<Bytes<Const<0>> as ToElementsFloor<u32>>::Output::VALUE, 0);
    assert_eq!(<Bytes<Const<0>> as ToElementsCeil<u32>>::Output::VALUE, 0);
    assert_eq!(<Bytes<Const<0>> as ToElementsExact<u32>>::Output::VALUE, 0);
    assert_eq!(
        <Elements<Const<{ usize::MAX }>> as ToBytes<()>>::Output::VALUE,
        0
    );
    let _ = <Elements<Const<
    {
        usize::MAX
    }>> as ToBytes<()>>::to_bytes();
    let _ = <Bytes<Const<0>> as ToElementsFloor<u32>>::to_elements_floor();
    let _ = <Bytes<Const<0>> as ToElementsCeil<u32>>::to_elements_ceil();
    let _ = <Bytes<Const<0>> as ToElementsExact<u32>>::to_elements_exact();
}

#[test]
fn conversions_compose_and_round_trip_exactly()
{
    type Count = Add<Const<1000>, Const<24>>;
    type Encoded = <Elements<Count> as ToBytes<u32>>::Output;
    type Decoded = <Encoded as ToElementsExact<u32>>::Output;
    type Reencoded = <Decoded as ToBytes<u32>>::Output;
    same_type(
        PhantomData::<<Decoded as Quantity>::Magnitude>,
        PhantomData::<ExactDiv<Mul<Count, SizeOf<u32>>, SizeOf<u32>>>,
    );
    assert_eq!(Decoded::VALUE, 1024);
    assert_eq!(Encoded::VALUE, 4096);
    assert_eq!(Reencoded::VALUE, 4096);
    let _ = <Encoded as ToElementsExact<u32>>::to_elements_exact();
    let _ = <Decoded as ToBytes<u32>>::to_bytes();
}

#[test]
fn generic_callers_can_rely_on_output_dimensions()
{
    fn require_bytes<Q: Quantity<Unit = ByteUnit>>()
    {
    }
    fn require_elements<Q: Quantity<Unit = ElementUnit>>()
    {
    }
    fn encode<Q: ToBytes<T>, T>() -> Q::Output
    {
        require_bytes::<Q::Output>();
        Q::to_bytes()
    }
    fn decode<Q: ToElementsExact<T>, T>() -> Q::Output
    {
        require_elements::<Q::Output>();
        Q::to_elements_exact()
    }
    let bytes    = encode::<Elements<Const<7>>, u16>();
    let elements = decode::<<Elements<Const<7>> as ToBytes<u16>>::Output, u16>();
    assert_eq!(mem::size_of_val(&bytes), 0);
    assert_eq!(mem::size_of_val(&elements), 0);
}

#[test]
fn dimensional_conversions_compile_tests()
{
    let cases = trybuild::TestCases::new();
    // The pass case forces code generation, including generic inline consts.
    cases.pass("tests/memory/pass/*.rs");
    cases.compile_fail("tests/memory/fail/*.rs");
}
