use std::{
    cell::Cell,
    panic::{catch_unwind, AssertUnwindSafe},
    rc::Rc,
};
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
#[test]
fn lifecycle_and_allocation_reuse()
{
    let mut b       = ScratchBuffer::<usize, C>::new();
    let physical    = b.allocated_capacity();
    let mut address = None;
    for _ in 0..10
    {
        let mut s = b.begin::<P>();
        let mut w = s.bounded::<Const<8>>();
        w.try_extend(0..8).unwrap();
        assert!(w.is_full());
        assert_eq!(w.remaining(), 0);
        let current = w.as_slice().as_ptr() as usize;
        if let Some(p) = address
        {
            assert_eq!(p, current)
        }
        address = Some(current);
        let v = w.finish();
        assert_eq!(v.as_slice(), &[0, 1, 2, 3, 4, 5, 6, 7]);
        let f = s.finish();
        assert_eq!(f.as_slice().len(), 8);
        f.reset();
        assert_eq!(b.len(), 0);
        assert_eq!(b.allocated_capacity(), physical);
    }
}
#[test]
fn bounded_error_retains_value_and_extension_is_partial()
{
    let mut b     = ScratchBuffer::<String, C>::new();
    let mut s     = b.begin::<P>();
    let mut w     = s.bounded::<Const<2>>();
    let mut input = (0..4).map(|i| i.to_string());
    let error     = w.try_extend(&mut input).unwrap_err();
    assert_eq!(error.0, "2");
    assert_eq!(input.next().unwrap(), "3");
    assert_eq!(w.as_slice(), &["0", "1"]);
    assert_eq!(w.try_push("owned".into()).unwrap_err().0, "owned");
    assert!(w.try_extend_from_slice(&["clone".into()]).is_err());
    assert_eq!(w.len(), 2);
}
#[test]
fn exact_arrays_blocks_and_linear_budgets()
{
    let mut b = ScratchBuffer::<i32, C>::new();
    let mut s = b.begin::<P>();
    let v = s
        .exact::<Const<4>>()
        .fill_blocks::<2>(|i| [i as i32 * 2, i as i32 * 2 + 1]);
    assert_eq!(v.as_slice(), &[0, 1, 2, 3]);
    let l = s.linear::<Const<4>>();
    let l = l.push(4).push_block([5, 6]).push(7);
    assert_eq!(l.remaining(), 0);
    let mut v = l.finish();
    assert_eq!(v.exact_blocks_mut::<2>().len(), 2);
    let (a, b) = v.split_static::<Const<1>>();
    a[0] = 10;
    b[0] = 20;
    assert_eq!(v.as_slice(), &[10, 20, 6, 7]);
    let f = s.finish();
    assert_eq!(f.as_slice().len(), 8);
}
#[test]
fn checkpoints_scopes_and_forgetting()
{
    let mut b = ScratchBuffer::<u32, C>::new();
    let mut s = b.begin::<P>();
    s.bounded::<Const<1>>().try_push(1).unwrap();
    s.scope(|scope|
        {
            let v = scope.exact::<Const<3>>().from_array([2, 3, 4]);
            assert_eq!(v.len(), 3);
        });
    {
        let mut cp = s.checkpoint();
        cp.exact::<Const<2>>().from_array([5, 6]);
        cp.commit();
    }
    {
        let mut cp = s.checkpoint();
        cp.exact::<Const<1>>().from_array([7]);
        cp.rollback();
    }
    {
        let mut cp = s.checkpoint();
        cp.exact::<Const<1>>().from_array([8]);
        std::mem::forget(cp);
    }
    assert!(s.try_bounded::<Const<8>>().is_err());
    let f = s.finish();
    assert_eq!(f.as_slice(), &[1, 5, 6, 8]);
}
struct Tracked(Rc<Cell<usize>>);
impl Drop for Tracked
{
    fn drop(&mut self)
    {
        self.0.set(self.0.get() + 1);
    }
}
#[test]
fn forgot_session_is_recovered_by_next_begin()
{
    let drops = Rc::new(Cell::new(0));
    let mut b = ScratchBuffer::<Tracked, C>::new();
    let mut s = b.begin::<P>();
    let mut w = s.bounded::<Const<3>>();
    w
        .try_extend((0..3).map(|_| Tracked(drops.clone())))
        .ok()
        .unwrap();
    std::mem::forget(w);
    std::mem::forget(s);
    assert_eq!(b.len(), 3);
    assert_eq!(drops.get(), 0);
    let s = b.begin::<P>();
    drop(s);
    assert_eq!(drops.get(), 3);
    assert_eq!(b.len(), 0);
}
#[test]
fn panic_during_initialization_or_iteration_drops_only_constructed_elements()
{
    let drops = Rc::new(Cell::new(0));
    let mut b = ScratchBuffer::<Tracked, C>::new();
    let cap   = b.allocated_capacity();
    assert!(catch_unwind(AssertUnwindSafe(|| {
        let mut s = b.begin::<P>();
        s.exact::<Const<8>>().fill_with(|i| {
            if i == 3 {
                panic!("generator")
            }
            Tracked(drops.clone())
        });
    }))
    .is_err());
    assert_eq!(drops.get(), 3);
    assert_eq!(b.len(), 0);
    assert!(catch_unwind(AssertUnwindSafe(|| {
        let mut s = b.begin::<P>();
        let mut w = s.bounded::<Const<8>>();
        let mut n = 0;
        let it = std::iter::from_fn(|| {
            n += 1;
            if n == 4 {
                panic!("iterator")
            }
            Some(Tracked(drops.clone()))
        });
        w.try_extend(it).ok();
    }))
    .is_err());
    assert_eq!(drops.get(), 6);
    assert_eq!(b.allocated_capacity(), cap);
}
#[test]
fn zst_destructors_and_zero_regions()
{
    use std::sync::atomic::{AtomicUsize, Ordering};
    static DROPS: AtomicUsize = AtomicUsize::new(0);
    struct Z;
    impl Drop for Z
    {
        fn drop(&mut self)
        {
            DROPS.fetch_add(1, Ordering::SeqCst);
        }
    }
    let mut b = ScratchBuffer::<Z, C>::new();
    {
        let mut s = b.begin::<P>();
        s.exact::<Const<0>>().fill_with(|_| unreachable!());
        s.exact::<Const<8>>().fill_with(|_| Z);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 8);
    assert_eq!(b.allocated_capacity(), usize::MAX);
    assert_eq!(b.capacity(), 8);
}
#[test]
fn destructor_panic_keeps_vec_valid()
{
    struct D(Rc<Cell<usize>>, bool);
    impl Drop for D
    {
        fn drop(&mut self)
        {
            self.0.set(self.0.get() + 1);
            if self.1
            {
                panic!("drop")
            }
        }
    }
    let count = Rc::new(Cell::new(0));
    let mut b = ScratchBuffer::<D, C>::new();
    assert!(catch_unwind(AssertUnwindSafe(|| {
        let mut s = b.begin::<P>();
        s.exact::<Const<2>>()
            .fill_with(|i| D(count.clone(), i == 0));
    }))
    .is_err());
    assert_eq!(b.len(), 0);
    drop(b.begin::<P>());
    assert_eq!(count.get(), 2);
}
#[test]
fn nested_plan_execution_and_parallel_disjoint_views()
{
    type A = Requirement<Elements<Const<2>>>;
    type B = Requirement<Elements<Const<3>>>;
    type Frame = Sequential<Concurrent<A, B>, Either<A, B>>;
    let mut b = ScratchBuffer::<usize, C>::new();
    let mut s = b.begin::<Frame>();
    let (sum, last) = s.run(|root|
        {
            root.sequential(
                |concurrent|
                {
                    concurrent.concurrent(
                        |i| i,
                        |i| 10 + i,
                        |mut left, mut right|
                        {
                            std::thread::scope(|scope|
                                {
                                    scope.spawn(||
                                        {
                                            for x in left.iter_mut()
                                            {
                                                *x += 1;
                                            }
                                        });
                                    scope.spawn(||
                                        {
                                            for x in right.iter_mut()
                                            {
                                                *x += 2;
                                            }
                                        });
                                });
                            left.iter().chain(right.iter()).sum::<usize>()
                        },
                    )
                },
                |either| either.right(|leaf| leaf.exact().fill_with(|i| i + 20).iter().sum::<usize>()),
            )
        });
    assert_eq!(sum, 42);
    assert_eq!(last, 63);
    assert_eq!(s.finish().as_slice().len(), 0);
}
#[test]
fn repetitions_and_exact_partitions()
{
    type A = Requirement<Elements<Const<2>>>;
    type Seq = RepeatSequential<A, Const<3>>;
    let mut b     = ScratchBuffer::<usize, C>::new();
    let mut s     = b.begin::<Seq>();
    let mut total = 0;
    s.run(|root|
        {
            root.repeat(|i, leaf|
                {
                    total += leaf.exact().fill_with(|j| i + j).iter().sum::<usize>();
                })
        });
    assert_eq!(total, 9);
    drop(s);
    type Many = RepeatConcurrent<A, Const<4>>;
    let mut s = b.begin::<Many>();
    s.run(|root|
        {
            root.all_concurrent(
                |i, j| i * 2 + j,
                |mut all|
                {
                    let partitions = all.partition_exact_mut::<4>();
                    std::thread::scope(|scope|
                        {
                            for p in partitions
                            {
                                scope.spawn(move ||
                                    {
                                        for x in p
                                        {
                                            *x += 100;
                                        }
                                    });
                            }
                        });
                    assert_eq!(all.as_slice(), &[100, 101, 102, 103, 104, 105, 106, 107]);
                },
            )
        });
}
#[test]
fn chunks_tails_and_uneven_dynamic_partitions()
{
    let mut b = ScratchBuffer::<i32, C>::new();
    let mut s = b.begin::<P>();
    let mut w = s.bounded::<Const<8>>();
    w.try_extend(0..5).unwrap();
    let mut view       = w.finish();
    let (blocks, tail) = view.as_chunks_mut::<2>();
    assert_eq!(blocks.len(), 2);
    assert_eq!(tail, &[4]);
    let parts = view.partition_mut::<3>();
    assert_eq!(parts.map(|s| s.len()), [2, 2, 1]);
    let parts = view.partition_mut::<8>();
    assert_eq!(parts.map(|s| s.len()), [1, 1, 1, 1, 1, 0, 0, 0]);
}
#[test]
fn all_small_lengths_preserve_capacity_and_partition_coverage()
{
    let mut b = ScratchBuffer::<usize, C>::new();
    let cap   = b.allocated_capacity();
    for n in 0..=8
    {
        let mut s = b.begin::<P>();
        let mut w = s.bounded::<Const<8>>();
        w.try_extend(0..n).unwrap();
        let mut v = w.finish();
        let parts = v.partition_mut::<3>();
        assert_eq!(parts.iter().map(|p| p.len()).sum::<usize>(), n);
        let mut pos = 0;
        for part in parts
        {
            for x in part
            {
                assert_eq!(*x, pos);
                pos += 1;
            }
        }
        drop(s);
        assert_eq!(b.allocated_capacity(), cap);
    }
}
#[cfg(feature = "scratch-metrics")]
#[test]
fn metrics_are_optional_and_observe_writes()
{
    let mut b = ScratchBuffer::<u8, C>::new();
    {
        let mut s = b.begin::<P>();
        let mut w = s.bounded::<Const<1>>();
        w.try_push(1).unwrap();
        assert!(w.try_push(2).is_err());
    }
    let m = b.metrics();
    assert_eq!(m.sessions, 1);
    assert_eq!(m.high_water, 1);
    assert_eq!(m.writes, 1);
    assert_eq!(m.rejected, 1);
}
#[test]
fn ownership_and_ctfe_compile_tests()
{
    let t = trybuild::TestCases::new();
    t.pass("tests/scratch_ui/pass/*.rs");
    t.compile_fail("tests/scratch_ui/fail/*.rs");
}
#[test]
fn compaction_and_clone_panic_keep_a_valid_prefix()
{
    let mut b = ScratchBuffer::<usize, C>::new();
    let mut s = b.begin::<P>();
    let mut w = s.bounded::<Const<8>>();
    w.try_extend(0..8).unwrap();
    w.retain(|x| x % 2 == 0);
    assert_eq!(w.as_slice(), &[0, 2, 4, 6]);
    assert_eq!(w.remaining(), 4);
    w.try_extend([8, 10]).unwrap();
    let f = s.finish();
    assert_eq!(f.as_slice(), &[0, 2, 4, 6, 8, 10]);
    struct ClonePanic(Rc<Cell<usize>>);
    impl Clone for ClonePanic
    {
        fn clone(&self) -> Self
        {
            let n = self.0.get();
            self.0.set(n + 1);
            if n == 2
            {
                panic!("clone")
            }
            Self(self.0.clone())
        }
    }
    let calls  = Rc::new(Cell::new(0));
    let mut b  = ScratchBuffer::<ClonePanic, C>::new();
    let mut s  = b.begin::<P>();
    let mut w  = s.bounded::<Const<8>>();
    let source = std::array::from_fn::<_, 4, _>(|_| ClonePanic(calls.clone()));
    assert!(catch_unwind(AssertUnwindSafe(|| {
        w.try_extend_from_slice(&source).ok();
    }))
    .is_err());
    assert_eq!(w.len(), 2);
}
#[test]
fn adjacent_explicit_regions_and_empty_plans()
{
    type Pair = RegionPair<ElementRegion<Const<0>, Const<2>>, ElementRegion<Const<2>, Const<3>>>;
    let mut b = ScratchBuffer::<usize, C>::new();
    let mut s = b.begin::<Pair>();
    let sum = s.run(|root|
        {
            root.regions(
                |i| i,
                |i| 10 + i,
                |a, b| a.iter().chain(b.iter()).sum::<usize>(),
            )
        });
    assert_eq!(sum, 34);
    drop(s);
    type Zero = RepeatSequential<Requirement<C>, Const<0>>;
    let mut s = b.begin::<Zero>();
    s.run(|root| root.repeat(|_, _| panic!("zero iterations")));
    drop(s);
    let mut s = b.begin::<Empty>();
    assert_eq!(s.exact::<Const<0>>().from_array([]).len(), 0);
}
#[test]
fn nested_plan_panic_and_both_conditional_paths()
{
    type A = Requirement<Elements<Const<2>>>;
    let drops = Rc::new(Cell::new(0));
    let mut b = ScratchBuffer::<Tracked, C>::new();
    assert!(catch_unwind(AssertUnwindSafe(|| {
        let mut s = b.begin::<Concurrent<A, A>>();
        s.run(|root| {
            root.concurrent(
                |_| Tracked(drops.clone()),
                |_| panic!("second region"),
                |_, _| (),
            )
        });
    }))
    .is_err());
    assert_eq!(drops.get(), 2);
    assert_eq!(b.len(), 0);
    let mut b = ScratchBuffer::<u8, C>::new();
    let mut s = b.begin::<Either<A, A>>();
    s.run(|root|
        {
            root.left(|leaf|
                {
                    assert_eq!(leaf.exact().from_array([1, 2]).as_slice(), &[1, 2]);
                })
        });
    drop(s);
    let mut s = b.begin::<P>();
    s.exact::<Const<8>>().fill_with(|i| i as u8);
    s.retain(|i| i % 2 == 0);
    assert_eq!(s.finish().as_slice(), &[0, 2, 4, 6]);
}
#[test]
fn reversed_adjacent_regions_preserve_declared_identity()
{
    type Pair = RegionPair<ElementRegion<Const<3>, Const<2>>, ElementRegion<Const<0>, Const<3>>>;
    let mut b = ScratchBuffer::<usize, C>::new();
    let mut s = b.begin::<Pair>();
    s.run(|root|
        {
            root.regions(
                |i| 10 + i,
                |i| i,
                |a, b|
                {
                    assert_eq!(a.as_slice(), &[10, 11]);
                    assert_eq!(b.as_slice(), &[0, 1, 2]);
                },
            )
        });
}
