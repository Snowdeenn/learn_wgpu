//! Reusable homogeneous scratch storage with checked prefix writers and slice views.
mod storage;
use crate::memory::*;
use crate::validation::{Nat, Proof};
use core::marker::PhantomData;
use std::collections::TryReserveError;
use storage::VecStorage;

/// Non-forgeable backend proof tied to T, P, and the exact capacity budget.
pub struct PlanProof<T, P: MemoryPlan, C: CountQuantity>(PhantomData<fn() -> (T, P, Budget<C>)>);

impl<T, P: MemoryPlan, C: CountQuantity<Unit = ElementUnit>> PlanProof<T, P, C>
where
    P::Quantity: Quantity<Unit = ElementUnit>,
{
    pub fn new() -> Self
    {
        let _ = <P as ValidatePlan<Budget<C>>>::validate_plan();
        ArrayLayout::<T, C::Magnitude>::validate();
        ArrayLayout::<T, Magnitude<P>>::validate();
        Self(PhantomData)
    }
}
/// Owns a Vec allocation with zero initialized elements. C is a logical element
/// capacity, independent of allocator rounding and Vec's usize::MAX ZST capacity.
/// Byte capacities require an explicit floor/ceil/exact conversion before use.
pub struct ScratchBuffer<T, C: CountQuantity<Unit = ElementUnit>>
{
    storage: VecStorage<T>,
    marker:  PhantomData<fn() -> C>,
}
impl<T, C: CountQuantity<Unit = ElementUnit>> ScratchBuffer<T, C>
{
    /// Validates the static allocation layout, then attempts a single reserve.

    /// Static validity cannot guarantee allocator success.

    pub fn try_new() -> Result<Self, TryReserveError>
    {
        let _ = Proof::<ValidLayout<ArrayLayout<T, C::Magnitude>>>::verify();
        const
        {
            let _ = C::VALUE;
        }
        Ok(Self
            {
                storage: VecStorage::try_new(C::VALUE)?,
                marker:  PhantomData,
            })
    }
    /// Panics if the allocator reports failure. Prefer try_new for recovery.

    pub fn new() -> Self
    {
        Self::try_new().expect("ScratchBuffer allocation failed")
    }
    pub fn try_new_for<P: MemoryPlan>() -> Result<Self, TryReserveError>
    where
        P::Quantity: Quantity<Unit = ElementUnit>,
    {
        let proof = PlanProof::<T, P, C>::new();
        Self::try_new_with(proof)
    }
    /// A proof for another T, plan, or budget has a different type.

    pub fn try_new_with<P: MemoryPlan>(_: PlanProof<T, P, C>) -> Result<Self, TryReserveError>
    where
        P::Quantity: Quantity<Unit = ElementUnit>,
    {
        Self::try_new()
    }
    /// Maximum logical number of elements, including for ZSTs.

    pub const fn capacity(&self) -> usize
    {
        C::VALUE
    }
    /// Vec capacity, which can exceed the logical capacity. For ZSTs usize::MAX.

    pub const fn allocated_capacity(&self) -> usize
    {
        self.storage.capacity()
    }
    /// Number of initialized elements, including data retained after a forgotten session.

    pub const fn len(&self) -> usize
    {
        self.storage.len()
    }
    pub const fn is_empty(&self) -> bool
    {
        self.len() == 0
    }
    pub const fn element_size(&self) -> usize
    {
        core::mem::size_of::<T>()
    }
    /// Logical footprint in CPU bytes, including padding inside T.

    pub const fn capacity_bytes(&self) -> usize
    {
        <ArrayLayout<T, C::Magnitude> as MemoryLayout>::Size::VALUE
    }
    /// Reserved Vec footprint; ZST storage occupies zero allocation bytes.

    pub const fn allocated_bytes(&self) -> usize
    {
        self.storage.capacity() * core::mem::size_of::<T>()
    }
    /// Guaranteed backend alignment, never an inferred address alignment.

    pub const fn guaranteed_alignment(&self) -> usize
    {
        core::mem::align_of::<T>()
    }
}

mod error;
mod state;
mod workspace;
pub use error::*;
pub use state::*;
#[cfg(feature = "scratch-metrics")]
pub use storage::Metrics;
pub use workspace::*;

mod plan;
mod session;
pub use plan::{ExecutablePlan, PlanScope};
pub use session::*;
