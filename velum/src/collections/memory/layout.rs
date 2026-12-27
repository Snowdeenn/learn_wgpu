//! CPU allocation layouts, following core::alloc::Layout, including its
//! rounded-size <= isize::MAX rule. Size is useful bytes; Occupied includes tail
//! padding. ArrayLayout exposes its element stride; AlignedLayout wraps the
//! entire L as a block and exposes the stride between such blocks.
use super::*;
use crate::validation::{AlignUp, Const, Mul, Nat, Proof, Proposition};
use core::{alloc::Layout, marker::PhantomData};
pub trait MemoryLayout: sealed::Layout
{
    type Size: Nat;
    type Align: Nat;
    type Stride: Nat;
    type Count: Nat;
    type Occupied: Nat;
    const VALID: bool = Layout::from_size_align(Self::Size::VALUE, Self::Align::VALUE).is_ok();
    fn validate()
    {
        let _ = Proof::<ValidLayout<Self>>::verify();
    }
}
pub struct TypeLayout<T>(PhantomData<T>);
pub struct ArrayLayout<T, N>(PhantomData<(T, N)>);
pub struct AlignedLayout<L, A>(PhantomData<(L, A)>);
pub struct ValidLayout<L: ?Sized>(PhantomData<L>);
impl<L: MemoryLayout + ?Sized> Proposition for ValidLayout<L>
{
    const VALUE: bool = L::VALID;
}
impl<T> sealed::Layout for TypeLayout<T>
{
}
impl<T> MemoryLayout for TypeLayout<T>
{
    type Size = SizeOf<T>;
    type Align = AlignOf<T>;
    type Stride = SizeOf<T>;
    type Count = Const<1>;
    type Occupied = SizeOf<T>;
}
impl<T, N: Nat> sealed::Layout for ArrayLayout<T, N>
{
}
impl<T, N: Nat> MemoryLayout for ArrayLayout<T, N>
{
    type Size = Mul<SizeOf<T>, N>;
    type Align = AlignOf<T>;
    type Stride = SizeOf<T>;
    type Count = N;
    type Occupied = Self::Size;
}
impl<L: MemoryLayout, A: Nat> sealed::Layout for AlignedLayout<L, A>
{
}
impl<L: MemoryLayout, A: Nat> MemoryLayout for AlignedLayout<L, A>
{
    type Size = L::Size;
    type Align = A;
    type Stride = AlignUp<L::Size, Self::Align>;
    type Count = L::Count;
    type Occupied = Self::Stride;
    const VALID: bool =
    {
        let alignment = A::VALUE;
        if !alignment.is_power_of_two()
        {
            false
        }
        else
        {
            L::VALID
            && alignment
            >= L::Align::VALUE
            && Layout::from_size_align(L::Size::VALUE, alignment).is_ok()
        }
    };
}
