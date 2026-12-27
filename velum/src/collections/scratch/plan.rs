//! Executable subset of homogeneous plans. Rights are borrowed or consumed.
//! Uninitialized concurrent regions are filled in prefix order, then split.
use super::{session::Checkpoint, storage::VecStorage, workspace::Writer, *};
use crate::validation::{Nat, Proposition};
use core::marker::PhantomData;
mod sealed
{
    pub trait Executable
    {
        const VALID: bool;
    }
}
pub trait ExecutablePlan:
    MemoryPlan<Quantity: Quantity<Unit = ElementUnit>> + sealed::Executable
{
    const EXECUTABLE: bool;
}
impl<P: MemoryPlan<Quantity: Quantity<Unit = ElementUnit>> + sealed::Executable> ExecutablePlan
    for P
{
    const EXECUTABLE: bool = <P as sealed::Executable>::VALID;
}
impl<N: Nat> sealed::Executable for Requirement<Elements<N>>
{
    const VALID: bool = true;
}
macro_rules! binary {
    ($p:ident) => {
        impl<A: ExecutablePlan, B: ExecutablePlan> sealed::Executable for $p<A, B>
        where
            Self: MemoryPlan<Quantity: Quantity<Unit = ElementUnit>>,
        {
            const VALID: bool = A::EXECUTABLE && B::EXECUTABLE;
        }
    };
}
binary!(Sequential);
binary!(Concurrent);
binary!(Either);
impl<A: ExecutablePlan, N: Nat> sealed::Executable for RepeatSequential<A, N>
where
    Self: MemoryPlan<Quantity: Quantity<Unit = ElementUnit>>,
{
    const VALID: bool = A::EXECUTABLE;
}
impl<A: ExecutablePlan, N: Nat> sealed::Executable for RepeatConcurrent<A, N>
where
    Self: MemoryPlan<Quantity: Quantity<Unit = ElementUnit>>,
{
    const VALID: bool = A::EXECUTABLE;
}
pub struct PlanScope<'a, T, P: ExecutablePlan>
{
    inner:  Writer<'a, T>,
    marker: PhantomData<fn() -> P>,
}
pub(super) fn run_child<T, P: ExecutablePlan, R>(
    storage: &mut VecStorage<T>,
    end: usize,
    f: impl for<'s> FnOnce(PlanScope<'s, T, P>) -> R,
) -> R
{
    let start = storage.len();
    let guard = Checkpoint::<T, Magnitude<P>>
    {
        storage,
        start,
        end,
        active: true,
        marker: PhantomData,
    };
    let inner = Writer::acquire::<Magnitude<P>>(guard.storage, end)
        .expect("plan prefix exceeds reserved region");
    f(PlanScope
        {
            inner,
            marker: PhantomData,
        })
}
impl<'a, T, N: Nat> PlanScope<'a, T, Requirement<Elements<N>>>
{
    pub fn bounded(self) -> BoundedWorkspace<'a, T, N>
    {
        BoundedWorkspace
        {
            inner:  self.inner,
            marker: PhantomData,
        }
    }
    pub fn exact(self) -> ExactWorkspace<'a, T, N>
    {
        ExactWorkspace
        {
            inner:  self.inner,
            marker: PhantomData,
        }
    }
    pub fn linear(self) -> LinearWorkspace<'a, T, N>
    {
        LinearWorkspace
        {
            inner:  self.inner,
            marker: PhantomData,
        }
    }
}
impl<T, A: ExecutablePlan, B: ExecutablePlan> PlanScope<'_, T, Sequential<A, B>>
where
    Sequential<A, B>: ExecutablePlan,
{
    pub fn sequential<R, S>(
        self,
        first: impl for<'s> FnOnce(PlanScope<'s, T, A>) -> R,
        second: impl for<'s> FnOnce(PlanScope<'s, T, B>) -> S,
    ) -> (R, S)
    {
        let end     = self.inner.limit;
        let storage = self.inner.storage;
        let a       = run_child::<T, A, R>(storage, end, first);
        let b       = run_child::<T, B, S>(storage, end, second);
        (a, b)
    }
}
impl<T, A: ExecutablePlan, B: ExecutablePlan> PlanScope<'_, T, Either<A, B>>
where
    Either<A, B>: ExecutablePlan,
{
    pub fn left<R>(self, f: impl for<'s> FnOnce(PlanScope<'s, T, A>) -> R) -> R
    {
        run_child::<T, A, R>(self.inner.storage, self.inner.limit, f)
    }
    pub fn right<R>(self, f: impl for<'s> FnOnce(PlanScope<'s, T, B>) -> R) -> R
    {
        run_child::<T, B, R>(self.inner.storage, self.inner.limit, f)
    }
}
impl<T, A: ExecutablePlan, N: Nat> PlanScope<'_, T, RepeatSequential<A, N>>
where
    RepeatSequential<A, N>: ExecutablePlan,
{
    pub fn repeat(self, mut f: impl for<'s> FnMut(usize, PlanScope<'s, T, A>))
    {
        for i in 0..N::VALUE
        {
            run_child::<T, A, ()>(self.inner.storage, self.inner.limit, |s| f(i, s));
        }
    }
}
impl<T, A: ExecutablePlan, B: ExecutablePlan> PlanScope<'_, T, Concurrent<A, B>>
where
    Concurrent<A, B>: ExecutablePlan,
{
    /// Both regions must be completely initialized in order before concurrent views exist.

    pub fn concurrent<R>(
        mut self,
        mut left: impl FnMut(usize) -> T,
        mut right: impl FnMut(usize) -> T,
        visit: impl for<'s> FnOnce(
            InitializedWorkspace<'s, T, Magnitude<A>>,
            InitializedWorkspace<'s, T, Magnitude<B>>,
        ) -> R,
    ) -> R
    {
        for i in 0..Magnitude::<A>::VALUE
        {
            assert!(self.inner.push(left(i)).is_ok());
        }
        for i in 0..Magnitude::<B>::VALUE
        {
            assert!(self.inner.push(right(i)).is_ok());
        }
        let end    = self.inner.storage.len();
        let slice  = &mut self.inner.storage.slice_mut()[self.inner.start..end];
        let (a, b) = slice.split_at_mut(Magnitude::<A>::VALUE);
        visit(
            InitializedWorkspace
            {
                slice:  a,
                marker: PhantomData,
            },
            InitializedWorkspace
            {
                slice:  b,
                marker: PhantomData,
            },
        )
    }
}
impl<T, A: ExecutablePlan, N: Nat> PlanScope<'_, T, RepeatConcurrent<A, N>>
where
    RepeatConcurrent<A, N>: ExecutablePlan,
{
    /// Exposes the fully initialized repetition footprint for scoped parallel slicing.

    pub fn all_concurrent<R>(
        mut self,
        mut generate: impl FnMut(usize, usize) -> T,
        visit: impl for<'s> FnOnce(InitializedWorkspace<'s, T, Magnitude<RepeatConcurrent<A, N>>>) -> R,
    ) -> R
    {
        for i in 0..N::VALUE
        {
            for j in 0..Magnitude::<A>::VALUE
            {
                assert!(self.inner.push(generate(i, j)).is_ok());
            }
        }
        let end   = self.inner.storage.len();
        let slice = &mut self.inner.storage.slice_mut()[self.inner.start..end];
        visit(InitializedWorkspace
            {
                slice,
                marker: PhantomData,
            })
    }
    /// Initialize all repetitions sequentially, then process disjoint views.

    pub fn concurrent(
        mut self,
        mut generate: impl FnMut(usize, usize) -> T,
        mut visit: impl for<'s> FnMut(usize, InitializedWorkspace<'s, T, Magnitude<A>>),
    )
    {
        for i in 0..N::VALUE
        {
            for j in 0..Magnitude::<A>::VALUE
            {
                assert!(self.inner.push(generate(i, j)).is_ok());
            }
        }
        let end      = self.inner.storage.len();
        let mut tail = &mut self.inner.storage.slice_mut()[self.inner.start..end];
        for i in 0..N::VALUE
        {
            let (head, rest) = tail.split_at_mut(Magnitude::<A>::VALUE);
            tail = rest;
            visit(
                i,
                InitializedWorkspace
                {
                    slice:  head,
                    marker: PhantomData,
                },
            );
        }
    }
}

/// Backend execution compatibility is evaluated at every begin, not inferred from a bound.
pub struct ExecutionValid<P>(PhantomData<fn() -> P>);
impl<P: ExecutablePlan> Proposition for ExecutionValid<P>
{
    const VALUE: bool = P::EXECUTABLE;
}
impl<O: Nat, S: Nat, R: Nat, U: Nat> sealed::Executable
    for RegionPair<ElementRegion<O, S>, ElementRegion<R, U>>
{
    const VALID: bool =
        (O::VALUE == 0 && R::VALUE == S::VALUE) || (R::VALUE == 0 && O::VALUE == U::VALUE);
}
impl<T, O: Nat, S: Nat, R: Nat, U: Nat>
    PlanScope<'_, T, RegionPair<ElementRegion<O, S>, ElementRegion<R, U>>>
{
    /// Adjacent explicit regions can use the same prefix-first initialization.

    pub fn regions<V>(
        mut self,
        mut left: impl FnMut(usize) -> T,
        mut right: impl FnMut(usize) -> T,
        visit: impl for<'s> FnOnce(InitializedWorkspace<'s, T, S>, InitializedWorkspace<'s, T, U>) -> V,
    ) -> V
    {
        let a_first = O::VALUE == 0;
        if a_first
        {
            for i in 0..S::VALUE
            {
                assert!(self.inner.push(left(i)).is_ok());
            }
            for i in 0..U::VALUE
            {
                assert!(self.inner.push(right(i)).is_ok());
            }
        }
        else
        {
            for i in 0..U::VALUE
            {
                assert!(self.inner.push(right(i)).is_ok());
            }
            for i in 0..S::VALUE
            {
                assert!(self.inner.push(left(i)).is_ok());
            }
        }
        let end   = self.inner.storage.len();
        let slice = &mut self.inner.storage.slice_mut()[self.inner.start..end];
        let (a, b) = if a_first
        {
            slice.split_at_mut(S::VALUE)
        }
        else
        {
            let (b, a) = slice.split_at_mut(U::VALUE);
            (a, b)
        };
        visit(
            InitializedWorkspace
            {
                slice:  a,
                marker: PhantomData,
            },
            InitializedWorkspace
            {
                slice:  b,
                marker: PhantomData,
            },
        )
    }
}
