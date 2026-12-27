use super::*;

#[test]
fn basic_arithmetic_and_boundaries()
{
    assert_eq!(Const::<0>::VALUE, 0);
    assert_eq!(Const::<{ usize::MAX }>::VALUE, usize::MAX);
    assert_eq!(Add::<Const<7>, Const<5>>::VALUE, 12);
    assert_eq!(Add::<Const<{ usize::MAX }>, Const<0>>::VALUE, usize::MAX);
    assert_eq!(Sub::<Const<7>, Const<5>>::VALUE, 2);
    assert_eq!(Sub::<Const<5>, Const<5>>::VALUE, 0);
    assert_eq!(Sub::<Const<{ usize::MAX }>, Const<0>>::VALUE, usize::MAX);
    assert_eq!(Mul::<Const<7>, Const<5>>::VALUE, 35);
    assert_eq!(Mul::<Const<{ usize::MAX }>, Const<0>>::VALUE, 0);
    assert_eq!(Mul::<Const<{ usize::MAX }>, Const<1>>::VALUE, usize::MAX);
    assert_eq!(Div::<Const<17>, Const<5>>::VALUE, 3);
    assert_eq!(Rem::<Const<17>, Const<5>>::VALUE, 2);
    assert_eq!(Div::<Const<0>, Const<5>>::VALUE, 0);
    assert_eq!(Rem::<Const<0>, Const<5>>::VALUE, 0);
    assert_eq!(Div::<Const<{ usize::MAX }>, Const<1>>::VALUE, usize::MAX);
    assert_eq!(Rem::<Const<{ usize::MAX }>, Const<1>>::VALUE, 0);
}

#[test]
fn powers_support_zero_and_full_usize_exponents()
{
    assert_eq!(Pow::<Const<2>, Const<10>>::VALUE, 1024);
    assert_eq!(Pow::<Const<3>, Const<5>>::VALUE, 243);
    assert_eq!(Pow::<Const<0>, Const<5>>::VALUE, 0);
    assert_eq!(Pow::<Const<0>, Const<0>>::VALUE, 1);
    assert_eq!(Pow::<Const<{ usize::MAX }>, Const<0>>::VALUE, 1);
    assert_eq!(Pow::<Const<{ usize::MAX }>, Const<1>>::VALUE, usize::MAX);
    assert_eq!(Pow::<Const<1>, Const<{ usize::MAX }>>::VALUE, 1);
    assert_eq!(Pow::<Const<0>, Const<{ usize::MAX }>>::VALUE, 0);
    #[cfg(target_pointer_width = "64")]
    assert_eq!(Pow::<Const<0>, Const<{ u32::MAX as usize + 1 }>>::VALUE, 0);
    assert_eq!(
        Pow::<Const<2>, Const<{ usize::BITS as usize - 1 }>>::VALUE,
        1usize << (usize::BITS - 1)
    );
}

#[test]
fn ceiling_division_avoids_intermediate_overflow()
{
    assert_eq!(CeilDiv::<Const<0>, Const<5>>::VALUE, 0);
    assert_eq!(CeilDiv::<Const<3>, Const<5>>::VALUE, 1);
    assert_eq!(CeilDiv::<Const<15>, Const<5>>::VALUE, 3);
    assert_eq!(CeilDiv::<Const<17>, Const<5>>::VALUE, 4);
    assert_eq!(
        CeilDiv::<Const<{ usize::MAX }>, Const<1>>::VALUE,
        usize::MAX
    );
    assert_eq!(
        CeilDiv::<Const<{ usize::MAX }>, Const<2>>::VALUE,
        usize::MAX / 2 + 1
    );
    assert_eq!(
        CeilDiv::<Const<{ usize::MAX }>, Const<{ usize::MAX }>>::VALUE,
        1
    );
}

#[test]
fn alignment_supports_arbitrary_nonzero_multiples()
{
    assert_eq!(AlignUp::<Const<0>, Const<8>>::VALUE, 0);
    assert_eq!(AlignDown::<Const<0>, Const<8>>::VALUE, 0);
    assert_eq!(AlignUp::<Const<16>, Const<8>>::VALUE, 16);
    assert_eq!(AlignDown::<Const<16>, Const<8>>::VALUE, 16);
    assert_eq!(AlignUp::<Const<17>, Const<8>>::VALUE, 24);
    assert_eq!(AlignDown::<Const<17>, Const<8>>::VALUE, 16);
    assert_eq!(AlignUp::<Const<7>, Const<5>>::VALUE, 10);
    assert_eq!(AlignDown::<Const<7>, Const<5>>::VALUE, 5);
    assert_eq!(AlignUp::<Const<3>, Const<5>>::VALUE, 5);
    assert_eq!(AlignDown::<Const<3>, Const<5>>::VALUE, 0);
    assert_eq!(
        AlignUp::<Const<{ usize::MAX }>, Const<1>>::VALUE,
        usize::MAX
    );
    assert_eq!(
        AlignDown::<Const<{ usize::MAX }>, Const<1>>::VALUE,
        usize::MAX
    );
    assert_eq!(
        AlignDown::<Const<{ usize::MAX }>, Const<2>>::VALUE,
        usize::MAX - 1
    );
    assert_eq!(
        AlignUp::<Const<1>, Const<{ usize::MAX }>>::VALUE,
        usize::MAX
    );
}

#[test]
fn min_and_max_cover_both_orders_and_equality()
{
    fn check<A: Nat, B: Nat>(min: usize, max: usize)
    {
        assert_eq!(Min::<A, B>::VALUE, min);
        assert_eq!(Max::<A, B>::VALUE, max);
    }
    check::<Const<3>, Const<8>>(3, 8);
    check::<Const<8>, Const<3>>(3, 8);
    check::<Const<5>, Const<5>>(5, 5);
    check::<Const<0>, Const<
    {
        usize::MAX
    }>>(0, usize::MAX);
}

#[test]
fn comparison_predicates_cover_order_equality_and_boundaries()
{
    fn check<A: Nat, B: Nat>(expected: [bool; 6])
    {
        assert_eq!(
            [
                Eq::<A, B>::VALUE,
                Ne::<A, B>::VALUE,
                Lt::<A, B>::VALUE,
                Le::<A, B>::VALUE,
                Gt::<A, B>::VALUE,
                Ge::<A, B>::VALUE,
            ],
            expected
        );
    }
    check::<Const<2>, Const<3>>([false, true, true, true, false, false]);
    check::<Const<3>, Const<2>>([false, true, false, false, true, true]);
    check::<Const<3>, Const<3>>([true, false, false, true, false, true]);
    check::<Const<0>, Const<0>>([true, false, false, true, false, true]);
    check::<Const<0>, Const<
    {
        usize::MAX
    }>>([false, true, true, true, false, false]);
    check::<Const<
    {
        usize::MAX
    }>, Const<0>>([false, true, false, false, true, true]);
}

#[test]
fn logical_connectors_follow_their_truth_tables()
{
    fn check<A: Proposition, B: Proposition>(expected: [bool; 6])
    {
        assert_eq!(
            [
                Not::<A>::VALUE,
                And::<A, B>::VALUE,
                Or::<A, B>::VALUE,
                Xor::<A, B>::VALUE,
                Implies::<A, B>::VALUE,
                If::<A, B>::VALUE,
            ],
            expected
        );
    }
    check::<False, False>([true, false, false, false, true, true]);
    check::<False, True>([true, false, true, true, true, false]);
    check::<True, False>([false, false, true, true, false, false]);
    check::<True, True>([false, true, true, false, true, true]);
}

#[test]
fn composed_proofs_work_in_const_and_runtime_contexts()
{
    type Size = AlignUp<Add<Const<7>, Const<10>>, Const<8>>;
    type Valid = And<Eq<Size, Const<24>>, Le<Size, Const<32>>>;
    const SIZE:  usize        = Size::VALUE;
    const PROOF: Proof<Valid> = Proof::verify();
    assert_eq!(SIZE, 24);
    let _: Proof<Valid> = PROOF;
    let _: Proof<Valid> = Proof::verify();
    let _: Proof<True>  = Proof::verify();
    assert_eq!(core::mem::size_of::<Proof<Valid>>(), 0);
}

#[test]
fn compile_time_validation()
{
    let cases = trybuild::TestCases::new();
    cases.pass("tests/validation/pass/*.rs");
    cases.compile_fail("tests/validation/fail/*.rs");
}
