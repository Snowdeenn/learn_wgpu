use core::marker::PhantomData;

use super::Nat;

pub struct Add<A, B>(PhantomData<(A, B)>);
pub struct Sub<A, B>(PhantomData<(A, B)>);
pub struct Mul<A, B>(PhantomData<(A, B)>);
pub struct Div<A, B>(PhantomData<(A, B)>);
pub struct Rem<A, B>(PhantomData<(A, B)>);
pub struct Pow<A, B>(PhantomData<(A, B)>);
pub struct CeilDiv<A, B>(PhantomData<(A, B)>);

/// Rounds A up to a multiple of the nonzero alignment B.
pub struct AlignUp<A, B>(PhantomData<(A, B)>);
/// Rounds A down to a multiple of the nonzero alignment B.
pub struct AlignDown<A, B>(PhantomData<(A, B)>);

pub struct Min<A, B>(PhantomData<(A, B)>);
pub struct Max<A, B>(PhantomData<(A, B)>);

impl<A: Nat, B: Nat> Nat for Add<A, B>
{
    const VALUE: usize = match A::VALUE.checked_add(B::VALUE)
    {
        Some(value) => value,
        None        => panic!("Static addition overflow"),
    };
}

impl<A: Nat, B: Nat> Nat for Sub<A, B>
{
    const VALUE: usize =
    {
        assert!(A::VALUE >= B::VALUE, "Static subtraction requires A >= B");
        A::VALUE - B::VALUE
    };
}

impl<A: Nat, B: Nat> Nat for Mul<A, B>
{
    const VALUE: usize = match A::VALUE.checked_mul(B::VALUE)
    {
        Some(value) => value,
        None        => panic!("Static mul overflow"),
    };
}

impl<A: Nat, B: Nat> Nat for Div<A, B>
{
    const VALUE: usize = match A::VALUE.checked_div(B::VALUE)
    {
        Some(value) => value,
        None        => panic!("Static division by zero"),
    };
}

impl<A: Nat, B: Nat> Nat for Rem<A, B>
{
    const VALUE: usize = match A::VALUE.checked_rem(B::VALUE)
    {
        Some(value) => value,
        None        => panic!("Static remainder by zero"),
    };
}

impl<A: Nat, B: Nat> Nat for Pow<A, B>
{
    const VALUE: usize =
    {
        let mut base     = A::VALUE;
        let mut exponent = B::VALUE;
        let mut result   = 1usize;

        while exponent != 0
        {
            if exponent % 2 != 0
            {
                result = match result.checked_mul(base)
                {
                    Some(value) => value,
                    None        => panic!("Static power overflow"),
                };
            }
            exponent /= 2;
            if exponent != 0
            {
                base = match base.checked_mul(base)
                {
                    Some(value) => value,
                    None        => panic!("Static power overflow"),
                };
            }
        }

        result
    };
}

impl<A: Nat, B: Nat> Nat for CeilDiv<A, B>
{
    const VALUE: usize =
    {
        assert!(B::VALUE != 0, "Static ceiling division by zero");
        let quotient = A::VALUE / B::VALUE;
        if A::VALUE % B::VALUE == 0
        {
            quotient
        }
        else
        {
            quotient + 1
        }
    };
}

impl<A: Nat, B: Nat> Nat for AlignUp<A, B>
{
    const VALUE: usize =
    {
        assert!(B::VALUE != 0, "Static alignment must be nonzero");
        let remainder = A::VALUE % B::VALUE;
        if remainder == 0
        {
            A::VALUE
        }
        else
        {
            match A::VALUE.checked_add(B::VALUE - remainder)
            {
                Some(value) => value,
                None        => panic!("Static alignment overflow"),
            }
        }
    };
}

impl<A: Nat, B: Nat> Nat for AlignDown<A, B>
{
    const VALUE: usize =
    {
        assert!(B::VALUE != 0, "Static alignment must be nonzero");
        A::VALUE - A::VALUE % B::VALUE
    };
}

impl<A: Nat, B: Nat> Nat for Min<A, B>
{
    const VALUE: usize = if A::VALUE < B::VALUE
    {
        A::VALUE
    }
    else
    {
        B::VALUE
    };
}

impl<A: Nat, B: Nat> Nat for Max<A, B>
{
    const VALUE: usize = if A::VALUE > B::VALUE
    {
        A::VALUE
    }
    else
    {
        B::VALUE
    };
}
