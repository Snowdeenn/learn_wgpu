use core::marker::PhantomData;

use crate::validation::Nat;

use super::sealed;

/// A sealed dimensional quantity whose magnitude is a symbolic `Nat` expression.
pub trait Quantity: sealed::Quantity
{
    type Unit;
    type Magnitude: Nat;
    type Rebind<N: Nat>: Quantity<Unit = Self::Unit, Magnitude = N>;

    /// Evaluates the magnitude using CTFE, rejecting invalid arithmetic.

    const VALUE: usize = Self::Magnitude::VALUE;
}

pub struct ByteUnit;
pub struct ElementUnit;
pub struct AlignmentUnit;
pub struct ByteOffsetUnit;
pub struct ElementOffsetUnit;

pub struct Bytes<N>(PhantomData<N>);
pub struct Element<N>(PhantomData<N>);
/// Plural spelling of the existing element-count quantity.
pub type Elements<N> = Element<N>;
pub struct Alignment<N>(PhantomData<N>);
pub struct ByteOffset<N>(PhantomData<N>);
pub struct ElementOffset<N>(PhantomData<N>);

macro_rules! quantity {
    ($quantity:ident, $unit:ident) => {
        impl<N: Nat> sealed::Quantity for $quantity<N> {}

        impl<N: Nat> Quantity for $quantity<N> {
            type Unit = $unit;
            type Magnitude = N;
            type Rebind<M: Nat> = $quantity<M>;
        }

        impl<N: Nat> $quantity<N> {
            /// Constructs a zero-sized quantity, forcing magnitude validation
            /// at compilation even when called outside a const context.
            pub const fn new() -> Self {
                const {
                    let _ = N::VALUE;
                }
                Self(PhantomData)
            }
        }
    };
}

quantity!(Bytes, ByteUnit);
quantity!(Element, ElementUnit);
quantity!(Alignment, AlignmentUnit);
quantity!(ByteOffset, ByteOffsetUnit);
quantity!(ElementOffset, ElementOffsetUnit);

/// The compilation target's size of `T`, including padding, in bytes.
pub struct SizeOf<T>(PhantomData<T>);
/// The compilation target's alignment of `T`, in bytes.
pub struct AlignOf<T>(PhantomData<T>);

impl<T> Nat for SizeOf<T>
{
    const VALUE: usize = core::mem::size_of::<T>();
}

impl<T> Nat for AlignOf<T>
{
    const VALUE: usize = core::mem::align_of::<T>();
}
