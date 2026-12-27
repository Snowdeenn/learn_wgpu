//! Borrowed sessions retain all ownership in Vec, including if forgotten.
use super::{plan::ExecutablePlan, workspace::Writer, *};
use crate::validation::{Le, Nat, Proof};
use core::marker::PhantomData;

pub struct Session<'a, T, C: CountQuantity<Unit = ElementUnit>, P: ExecutablePlan, S>
{
    pub(super) buffer: Option<&'a mut ScratchBuffer<T, C>>,
    pub(super) marker: PhantomData<fn() -> (P, S)>,
}
impl<T, C: CountQuantity<Unit = ElementUnit>, P: ExecutablePlan, S> Drop
    for Session<'_, T, C, P, S>
{
    fn drop(&mut self)
    {
        if let Some(buffer) = self.buffer.as_mut()
        {
            buffer.storage.clear();
        }
    }
}
impl<'a, T, C: CountQuantity<Unit = ElementUnit>, P: ExecutablePlan> Session<'a, T, C, P, Writing>
{
    /// Initialized prefix length for this session.

    pub fn len(&self) -> usize
    {
        self.buffer.as_ref().unwrap().storage.len()
    }
    pub fn is_empty(&self) -> bool
    {
        self.len() == 0
    }
    pub fn capacity(&self) -> usize
    {
        Magnitude::<P>::VALUE
    }
    pub fn remaining(&self) -> usize
    {
        self.capacity() - self.len()
    }
    pub fn finish(mut self) -> Session<'a, T, C, P, Finished>
    {
        Session
        {
            buffer: self.buffer.take(),
            marker: PhantomData,
        }
    }
    /// A scoped plan execution cannot return references into the reused storage.

    pub fn run<R>(&mut self, f: impl for<'s> FnOnce(PlanScope<'s, T, P>) -> R) -> R
    {
        let storage = &mut self.buffer.as_mut().unwrap().storage;
        assert!(
            storage.len() == 0,
            "run requires an empty prefix; use reset or a new session"
        );
        super::plan::run_child::<T, P, R>(storage, Magnitude::<P>::VALUE, f)
    }
}
// Free-form acquisition is restricted to a single flexible requirement leaf.
impl<T, C: CountQuantity<Unit = ElementUnit>, Limit: Nat>
    Session<'_, T, C, Requirement<Elements<Limit>>, Writing>
{
    pub fn retain(&mut self, keep: impl FnMut(&T) -> bool)
    {
        self.buffer.as_mut().unwrap().storage.retain_tail(0, keep);
    }
    pub fn try_bounded<N: Nat>(&mut self) -> Result<BoundedWorkspace<'_, T, N>, AcquireError>
    {
        let _ = Proof::<Le<N, Limit>>::verify();
        Ok(BoundedWorkspace
            {
                inner:  Writer::acquire::<N>(&mut self.buffer.as_mut().unwrap().storage, Limit::VALUE)?,
                marker: PhantomData,
            })
    }
    pub fn bounded<N: Nat>(&mut self) -> BoundedWorkspace<'_, T, N>
    {
        self
            .try_bounded()
            .expect("workspace exceeds remaining session prefix")
    }
    pub fn exact<N: Nat>(&mut self) -> ExactWorkspace<'_, T, N>
    {
        let w = self.bounded::<N>();
        ExactWorkspace
        {
            inner:  w.inner,
            marker: PhantomData,
        }
    }
    pub fn linear<N: Nat>(&mut self) -> LinearWorkspace<'_, T, N>
    {
        let w = self.bounded::<N>();
        LinearWorkspace
        {
            inner:  w.inner,
            marker: PhantomData,
        }
    }
    pub fn checkpoint(&mut self) -> Checkpoint<'_, T, Limit>
    {
        let storage = &mut self.buffer.as_mut().unwrap().storage;
        let start   = storage.len();
        Checkpoint
        {
            storage,
            start,
            end:    Limit::VALUE,
            active: true,
            marker: PhantomData,
        }
    }
    pub fn scope<R>(&mut self, f: impl for<'s> FnOnce(&mut Checkpoint<'s, T, Limit>) -> R) -> R
    {
        let mut checkpoint = self.checkpoint();
        f(&mut checkpoint)
    }
}
impl<T, C: CountQuantity<Unit = ElementUnit>, P: ExecutablePlan> Session<'_, T, C, P, Finished>
{
    pub fn as_slice(&self) -> &[T]
    {
        self.buffer.as_ref().unwrap().storage.slice()
    }
    pub fn as_mut_slice(&mut self) -> &mut [T]
    {
        self.buffer.as_mut().unwrap().storage.slice_mut()
    }
    /// Consumes finished rights and destroys the initialized prefix, retaining allocation.

    pub fn reset(self)
    {
    }
}
/// A linear, borrowed checkpoint. Rollback restores only the appended prefix,
/// never mutations to elements that existed before this checkpoint.
/// Forgetting a checkpoint keeps its elements owned by Vec; it grants no access rights.
pub struct Checkpoint<'a, T, N: Nat>
{
    pub(super) storage: &'a mut storage::VecStorage<T>,
    pub(super) start:   usize,
    pub(super) end:     usize,
    pub(super) active:  bool,
    pub(super) marker:  PhantomData<fn() -> N>,
}
impl<T, N: Nat> Drop for Checkpoint<'_, T, N>
{
    fn drop(&mut self)
    {
        if self.active
        {
            self.storage.truncate(self.start);
        }
    }
}
impl<T, N: Nat> Checkpoint<'_, T, N>
{
    pub fn try_bounded<K: Nat>(&mut self) -> Result<BoundedWorkspace<'_, T, K>, AcquireError>
    {
        let _ = Proof::<Le<K, N>>::verify();
        Ok(BoundedWorkspace
            {
                inner:  Writer::acquire::<K>(self.storage, self.end)?,
                marker: PhantomData,
            })
    }
    pub fn bounded<K: Nat>(&mut self) -> BoundedWorkspace<'_, T, K>
    {
        self.try_bounded().expect("scope exceeds remaining prefix")
    }
    pub fn exact<K: Nat>(&mut self) -> ExactWorkspace<'_, T, K>
    {
        let w = self.bounded::<K>();
        ExactWorkspace
        {
            inner:  w.inner,
            marker: PhantomData,
        }
    }
    pub fn linear<K: Nat>(&mut self) -> LinearWorkspace<'_, T, K>
    {
        let w = self.bounded::<K>();
        LinearWorkspace
        {
            inner:  w.inner,
            marker: PhantomData,
        }
    }
    pub fn rollback(self)
    {
    }
    pub fn commit(mut self)
    {
        self.active = false;
    }
}
impl<T, C: CountQuantity<Unit = ElementUnit>> ScratchBuffer<T, C>
{
    pub fn begin<P: ExecutablePlan>(&mut self) -> Session<'_, T, C, P, Writing>
    {
        let proof = PlanProof::<T, P, C>::new();
        self.begin_with(&proof)
    }
    /// Reuses a proof tied exactly to T, P, and C; borrowing still distributes rights.

    pub fn begin_with<P: ExecutablePlan>(&mut self, _proof: &PlanProof<T, P, C>,) -> Session<'_, T, C, P, Writing>
    {
        let _ = Proof::<super::plan::ExecutionValid<P>>::verify();
        self.storage.begin();
        Session
        {
            buffer: Some(self),
            marker: PhantomData,
        }
    }
    /// Drops retained initialized elements, including after mem::forget(session).

    pub fn reset(&mut self)
    {
        self.storage.clear();
    }
    /// Same prefix cleanup as reset; allocation and optional lifetime metrics remain.

    pub fn clear(&mut self)
    {
        self.reset();
    }
    #[cfg(feature = "scratch-metrics")]
    pub const fn metrics(&self) -> Metrics
    {
        self.storage.metrics()
    }
}
