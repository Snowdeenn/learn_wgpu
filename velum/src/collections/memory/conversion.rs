use core::marker::PhantomData;

use crate::validation::{CeilDiv, Const, Div, Eq, Mul, Nat, Proof, Rem};

use super::{sealed, ByteUnit, Bytes, ElementUnit, Elements, Quantity, SizeOf};

/// Exact symbolic division. Evaluation requires a nonzero divisor and no
/// remainder. Merely naming this type does not evaluate these preconditions.
pub struct ExactDiv<A, B>(PhantomData<(A, B)>);

impl<A: Nat, B: Nat> Nat for ExactDiv<A, B>
{
    const VALUE: usize =
    {
        // Rem and Div reject zero; Proof rejects a nonzero remainder.
        let _ = Proof::<Eq<Rem<A, B>, Const<0>>>::verify();
        Div::<A, B>::VALUE
    };
}

/// Transforms an element count into a symbolic byte count. ZSTs are allowed.
pub trait ToBytes<T>: Quantity<Unit = ElementUnit> + sealed::ToBytes<T>
{
    type Output: Quantity<Unit = ByteUnit>;

    /// Produces a zero-sized result and forces its CTFE validation.

    fn to_bytes() -> Self::Output;
}

/// Transforms bytes into a whole-element count, discarding a partial element.
pub trait ToElementsFloor<T>: Quantity<Unit = ByteUnit> + sealed::ToElementsFloor<T>
{
    type Output: Quantity<Unit = ElementUnit>;

    /// Produces a zero-sized result. A ZST is rejected at compilation.

    fn to_elements_floor() -> Self::Output;
}

/// Transforms bytes into enough elements to cover them, without the avoidable
/// intermediate overflow of `(bytes + size - 1) / size`.
pub trait ToElementsCeil<T>: Quantity<Unit = ByteUnit> + sealed::ToElementsCeil<T>
{
    type Output: Quantity<Unit = ElementUnit>;

    /// Produces a zero-sized result. A ZST is rejected at compilation.

    fn to_elements_ceil() -> Self::Output;
}

/// Transforms bytes into an exact element count. A nonzero remainder or ZST
/// fails CTFE when the result is evaluated or the conversion function is used.
pub trait ToElementsExact<T>: Quantity<Unit = ByteUnit> + sealed::ToElementsExact<T>
{
    type Output: Quantity<Unit = ElementUnit>;

    /// Produces a zero-sized result, forcing divisibility and size validation.

    fn to_elements_exact() -> Self::Output;
}

impl<N: Nat, T> sealed::ToBytes<T> for Elements<N>
{
}
impl<N: Nat, T> sealed::ToElementsFloor<T> for Bytes<N>
{
}
impl<N: Nat, T> sealed::ToElementsCeil<T> for Bytes<N>
{
}
impl<N: Nat, T> sealed::ToElementsExact<T> for Bytes<N>
{
}

impl<N: Nat, T> ToBytes<T> for Elements<N>
{
    type Output = Bytes<Mul<N, SizeOf<T>>>;

    fn to_bytes() -> Self::Output
    {
        Self::Output::new()
    }
}

impl<N: Nat, T> ToElementsFloor<T> for Bytes<N>
{
    type Output = Elements<Div<N, SizeOf<T>>>;

    fn to_elements_floor() -> Self::Output
    {
        Self::Output::new()
    }
}

impl<N: Nat, T> ToElementsCeil<T> for Bytes<N>
{
    type Output = Elements<CeilDiv<N, SizeOf<T>>>;

    fn to_elements_ceil() -> Self::Output
    {
        Self::Output::new()
    }
}

impl<N: Nat, T> ToElementsExact<T> for Bytes<N>
{
    type Output = Elements<ExactDiv<N, SizeOf<T>>>;

    fn to_elements_exact() -> Self::Output
    {
        Self::Output::new()
    }
}
