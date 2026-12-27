//! Static dimensional quantities and symbolic conversions.
//!
//! Converting a type builds an expression; only reading `Quantity::VALUE` or
//! calling a checked constructor/conversion evaluates it. A projected `Output`
//! type alone is not proof that its magnitude is valid. On stable Rust, numeric
//! predicates cannot be used as generic trait bounds, so invalid expressions are
//! rejected by CTFE when evaluated or when a checked entry point is instantiated.
//!
//! `Quantity` and conversion traits are sealed. Values have private fields and
//! checked constructors; there is no unchecked construction or runtime arithmetic.
//! Conversion functions are ordinary trait functions because stable Rust does
//! not support const trait methods. Their validation runs in an inline const;
//! use an output's `VALUE` or concrete `new()` in const contexts.
//!
//! Counts convert only between elements and bytes. Offsets and alignments retain
//! distinct units and do not implement these count conversions. `Alignment<N>`
//! labels a dimension; it does not assert nonzero or power-of-two alignment.
//! `SizeOf<T>` and `AlignOf<T>` describe the compilation target's Rust layout,
//! not a GPU, serialization, or packed layout. Byte-to-element conversions reject
//! ZSTs, including for zero bytes; element-to-byte conversions permit them.
//!
//! These checks guarantee static dimensions and arithmetic, not allocation,
//! pointer alignment, initialization, lifetimes, or safe memory access. The
//! magnitude can be any existing `Nat` expression; its implementation remains
//! responsible for its own arithmetic semantics.

mod budget;
mod conversion;
mod unit;

pub use conversion::{ExactDiv, ToBytes, ToElementsCeil, ToElementsExact, ToElementsFloor};
pub use unit::{
    AlignOf, Alignment, AlignmentUnit, ByteOffset, ByteOffsetUnit, ByteUnit, Bytes, Element,
    ElementOffset, ElementOffsetUnit, ElementUnit, Elements, Quantity, SizeOf,
};

mod sealed
{
    pub trait Quantity
    {
    }
    pub trait BytePosition
    {
    }
    pub trait Count
    {
    }
    pub trait Budget
    {
    }
    pub trait Requirement
    {
    }
    pub trait Layout
    {
    }
    pub trait Region
    {
    }
    pub trait Plan
    {
    }
    pub trait ToBytes<T>
    {
    }
    pub trait ToElementsFloor<T>
    {
    }
    pub trait ToElementsCeil<T>
    {
    }
    pub trait ToElementsExact<T>
    {
    }
}

#[cfg(test)]
mod tests;

mod ops;
pub use budget::*;
pub use ops::*;

mod alignment;
pub use alignment::*;

mod layout;
pub use layout::*;

mod region;
pub use region::*;

mod plan;
pub use plan::*;

#[cfg(test)]
mod infrastructure_tests;
