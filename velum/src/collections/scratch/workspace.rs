//! Writers exclusively borrow storage; views borrow only initialized slices.
use super::{error::*, state::*, storage::VecStorage};
use crate::memory::*;
use crate::validation::{Const, Eq, Le, Nat, Proof, Sub};
use core::{marker::PhantomData, slice};
pub(super) struct Writer<'a, T>
{
    pub(super) storage: &'a mut VecStorage<T>,
    pub(super) start:   usize,
    pub(super) limit:   usize,
}
impl<'a, T> Writer<'a, T>
{
    pub(super) fn acquire<N: Nat>(storage: &'a mut VecStorage<T>, end: usize,) -> Result<Self, AcquireError>
    {
        let start     = storage.len();
        let remaining = end.saturating_sub(start);
        if N::VALUE > remaining
        {
            return Err(AcquireError
                {
                    requested: N::VALUE,
                    remaining,
                });
        }
        Ok(Self
            {
                storage,
                start,
                limit: start + N::VALUE,
            })
    }
    pub(super) fn push(&mut self, value: T) -> Result<(), CapacityError<T>>
    {
        if self.storage.len() >= self.limit
        {
            self.storage.reject();
            return Err(CapacityError(value));
        }
        self.storage.push(value);
        Ok(())
    }
    fn len(&self) -> usize
    {
        self.storage.len() - self.start
    }
    fn remaining(&self) -> usize
    {
        self.limit - self.storage.len()
    }
    fn slice(&self) -> &[T]
    {
        &self.storage.slice()[self.start..]
    }
    fn slice_mut(&mut self) -> &mut [T]
    {
        &mut self.storage.slice_mut()[self.start..]
    }
    fn view<N: Nat, S>(self) -> InitializedWorkspace<'a, T, N, S>
    {
        let end = self.storage.len();
        InitializedWorkspace
        {
            slice:  &mut self.storage.slice_mut()[self.start..end],
            marker: PhantomData,
        }
    }
}
pub struct BoundedWorkspace<'a, T, N: Nat>
{
    pub(super) inner:  Writer<'a, T>,
    pub(super) marker: PhantomData<fn() -> N>,
}
impl<'a, T, N: Nat> BoundedWorkspace<'a, T, N>
{
    pub fn try_push(&mut self, value: T) -> Result<(), CapacityError<T>>
    {
        self.inner.push(value)
    }
    /// Partial extension: accepted values remain; the first rejected value is returned.

    /// Passing &mut an iterator preserves its unconsumed suffix. Panics preserve the prefix.

    pub fn try_extend<I: IntoIterator<Item = T>>(&mut self, values: I,) -> Result<(), CapacityError<T>>
    {
        for v in values
        {
            self.try_push(v)?;
        }
        Ok(())
    }
    /// Capacity failure is atomic. A Clone panic can leave an initialized prefix.

    pub fn try_extend_from_slice(&mut self, values: &[T]) -> Result<(), CapacityError<()>>
    where
        T: Clone,
    {
        if values.len() > self.remaining()
        {
            self.inner.storage.reject();
            return Err(CapacityError(()));
        }
        for v in values
        {
            let result = self.try_push(v.clone());
            assert!(result.is_ok());
        }
        Ok(())
    }
    /// Stable in-place filtering of the initialized tail; no allocation or padding values.

    pub fn retain(&mut self, keep: impl FnMut(&T) -> bool)
    {
        self.inner.storage.retain_tail(self.inner.start, keep);
    }
    pub fn len(&self) -> usize
    {
        self.inner.len()
    }
    pub fn capacity(&self) -> usize
    {
        N::VALUE
    }
    pub fn remaining(&self) -> usize
    {
        self.inner.remaining()
    }
    pub fn is_empty(&self) -> bool
    {
        self.len() == 0
    }
    pub fn is_full(&self) -> bool
    {
        self.remaining() == 0
    }
    pub fn as_slice(&self) -> &[T]
    {
        self.inner.slice()
    }
    pub fn as_mut_slice(&mut self) -> &mut [T]
    {
        self.inner.slice_mut()
    }
    pub fn finish(self) -> InitializedWorkspace<'a, T, N, PartiallyInitialized>
    {
        self.inner.view()
    }
}
pub struct ExactWorkspace<'a, T, N: Nat, S = Uninitialized>
{
    pub(super) inner:  Writer<'a, T>,
    pub(super) marker: PhantomData<fn() -> (N, S)>,
}
impl<'a, T, N: Nat> ExactWorkspace<'a, T, N, Uninitialized>
{
    pub fn fill_with(mut self, mut generate: impl FnMut(usize) -> T,) -> InitializedWorkspace<'a, T, N, Initialized>
    {
        for i in 0..N::VALUE
        {
            let value = generate(i);
            assert!(self.inner.push(value).is_ok());
        }
        self.inner.view()
    }
    pub fn from_array<const K: usize>(mut self, values: [T; K],) -> InitializedWorkspace<'a, T, N, Initialized>
    {
        let _ = Proof::<Eq<N, Const<K>>>::verify();
        for value in values
        {
            assert!(self.inner.push(value).is_ok());
        }
        self.inner.view()
    }
    pub fn fill_blocks<const K: usize>(
        mut self,
        mut generate: impl FnMut(usize) -> [T; K],
    ) -> InitializedWorkspace<'a, T, N, Initialized>
    {
        let _ = Proof::<MultipleOf<N, Const<K>>>::verify();
        for i in 0..N::VALUE / K
        {
            for value in generate(i)
            {
                assert!(self.inner.push(value).is_ok());
            }
        }
        self.inner.view()
    }
}
pub struct LinearWorkspace<'a, T, N: Nat, Total: Nat = N>
{
    pub(super) inner:  Writer<'a, T>,
    pub(super) marker: PhantomData<fn() -> (N, Total)>,
}
impl<'a, T, N: Nat, Total: Nat> LinearWorkspace<'a, T, N, Total>
{
    pub fn push(mut self, value: T) -> LinearWorkspace<'a, T, Sub<N, Const<1>>, Total>
    {
        let _ = <Budget<Elements<N>> as Remaining<Requirement<Elements<Const<1>>>>>::remaining();
        assert!(self.inner.push(value).is_ok());
        LinearWorkspace
        {
            inner:  self.inner,
            marker: PhantomData,
        }
    }
    pub fn push_block<const K: usize>(mut self, values: [T; K],) -> LinearWorkspace<'a, T, Sub<N, Const<K>>, Total>
    {
        let _ = <Budget<Elements<N>> as Remaining<Requirement<Elements<Const<K>>>>>::remaining();
        for value in values
        {
            assert!(self.inner.push(value).is_ok());
        }
        LinearWorkspace
        {
            inner:  self.inner,
            marker: PhantomData,
        }
    }
    pub fn remaining(&self) -> usize
    {
        N::VALUE
    }
    pub fn finish(self) -> InitializedWorkspace<'a, T, Total, Initialized>
    {
        let _ = Proof::<Eq<N, Const<0>>>::verify();
        self.inner.view()
    }
    pub fn finish_partial(self) -> InitializedWorkspace<'a, T, Total, PartiallyInitialized>
    {
        self.inner.view()
    }
}
/// A view never owns or changes allocation, reservation, or Vec length.
pub struct InitializedWorkspace<'a, T, N: Nat, S = Initialized>
{
    pub(super) slice:  &'a mut [T],
    pub(super) marker: PhantomData<fn() -> (N, S)>,
}
impl<'a, T, N: Nat, S> InitializedWorkspace<'a, T, N, S>
{
    pub fn as_slice(&self) -> &[T]
    {
        self.slice
    }
    pub fn as_mut_slice(&mut self) -> &mut [T]
    {
        self.slice
    }
    pub fn len(&self) -> usize
    {
        self.slice.len()
    }
    pub fn capacity(&self) -> usize
    {
        N::VALUE
    }
    pub fn is_empty(&self) -> bool
    {
        self.slice.is_empty()
    }
    pub fn get(&self, i: usize) -> Option<&T>
    {
        self.slice.get(i)
    }
    pub fn get_mut(&mut self, i: usize) -> Option<&mut T>
    {
        self.slice.get_mut(i)
    }
    pub fn iter(&self) -> slice::Iter<'_, T>
    {
        self.slice.iter()
    }
    pub fn iter_mut(&mut self) -> slice::IterMut<'_, T>
    {
        self.slice.iter_mut()
    }
    pub fn chunks(&self, n: usize) -> slice::Chunks<'_, T>
    {
        self.slice.chunks(n)
    }
    pub fn chunks_mut(&mut self, n: usize) -> slice::ChunksMut<'_, T>
    {
        self.slice.chunks_mut(n)
    }
    pub fn split_at(&self, n: usize) -> (&[T], &[T])
    {
        self.slice.split_at(n)
    }
    pub fn split_at_mut(&mut self, n: usize) -> (&mut [T], &mut [T])
    {
        self.slice.split_at_mut(n)
    }
    pub fn as_chunks<const K: usize>(&self) -> (&[[T; K]], &[T])
    {
        let _ = Proof::<NonZero<Const<K>>>::verify();
        self.slice.as_chunks::<K>()
    }
    pub fn as_chunks_mut<const K: usize>(&mut self) -> (&mut [[T; K]], &mut [T])
    {
        let _ = Proof::<NonZero<Const<K>>>::verify();
        self.slice.as_chunks_mut::<K>()
    }
    /// Balanced disjoint partitions; the first partitions receive the remainder.

    pub fn partition_mut<const K: usize>(&mut self) -> [&mut [T]; K]
    {
        let _        = Proof::<NonZero<Const<K>>>::verify();
        let length   = self.len();
        let mut tail = &mut *self.slice;
        core::array::from_fn(|i|
            {
                let n            = length / K + usize::from(i < length % K);
                let (head, rest) = core::mem::take(&mut tail).split_at_mut(n);
                tail = rest;
                head
            })
    }
    /// Heterogeneous initialized prefix partitions. No allocation of metadata.

    pub fn split_static<A: Nat>(&mut self) -> (&mut [T], &mut [T])
    {
        let _ = Proof::<Le<A, N>>::verify();
        assert!(A::VALUE <= self.len(), "partial prefix too short");
        self.slice.split_at_mut(A::VALUE)
    }
    pub fn guaranteed_alignment(&self) -> usize
    {
        core::mem::align_of::<T>()
    }
}
impl<T, N: Nat> InitializedWorkspace<'_, T, N, Initialized>
{
    pub fn partition_exact_mut<const K: usize>(&mut self) -> [&mut [T]; K]
    {
        let _ = Proof::<Partitionable<ElementRegion<Const<0>, N>, Const<K>>>::verify();
        self.partition_mut::<K>()
    }

    pub fn exact_blocks_mut<const K: usize>(&mut self) -> &mut [[T; K]]
    {
        let _ = Proof::<MultipleOf<N, Const<K>>>::verify();
        self.slice.as_chunks_mut::<K>().0
    }
}
