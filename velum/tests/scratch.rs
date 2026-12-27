use std::sync::atomic::{AtomicUsize, Ordering};
use velum::{
    memory::*,
    validation::{Const, Proposition},
    ScratchBuffer,
};
type Capacity = Elements<Const<4096>>;
type Frame = Sequential<
    Concurrent<Requirement<Elements<Const<1024>>>, Requirement<Elements<Const<512>>>>,
    Requirement<Elements<Const<2048>>>,
>;
#[test]
fn construction_with_and_without_plan()
{
    let s = ScratchBuffer::<u32, Capacity>::try_new_for::<Frame>().unwrap();
    assert_eq!(s.capacity(), 4096);
    assert!(s.allocated_capacity() >= 4096);
    assert_eq!(s.len(), 0);
    assert!(s.is_empty());
    assert_eq!(s.element_size(), 4);
    assert_eq!(s.guaranteed_alignment(), std::mem::align_of::<u32>());
    let p = velum::collections::scratch::PlanProof::<u32, Frame, Capacity>::new();
    let _ = ScratchBuffer::<u32, Capacity>::try_new_with(p).unwrap();
    let _ = ScratchBuffer::<u32, Capacity>::new();
}
#[test]
fn zero_and_zst_capacities_remain_logical()
{
    let empty = ScratchBuffer::<String, Elements<Const<0>>>::try_new().unwrap();
    assert_eq!(empty.capacity(), 0);
    assert_eq!(empty.allocated_capacity(), 0);
    let zst = ScratchBuffer::<(), Elements<Const<7>>>::new();
    assert_eq!(zst.capacity(), 7);
    assert_eq!(zst.allocated_capacity(), usize::MAX);
    assert_eq!(zst.len(), 0);
    let huge = ScratchBuffer::<(), Elements<Const<
    {
        usize::MAX
    }>>>::try_new()
        .unwrap();
    assert_eq!(huge.capacity(), usize::MAX);
}
#[test]
fn construction_does_not_initialize_or_require_copy_clone_default()
{
    static DROPS: AtomicUsize = AtomicUsize::new(0);
    struct Owned(String);
    impl Drop for Owned
    {
        fn drop(&mut self)
        {
            let _ = &self.0;
            DROPS.fetch_add(1, Ordering::SeqCst);
        }
    }
    let s = ScratchBuffer::<Owned, Elements<Const<32>>>::new();
    drop(s);
    assert_eq!(DROPS.load(Ordering::SeqCst), 0);
}
#[test]
fn explicit_byte_capacity_policy()
{
    type C = <Bytes<Const<17>> as ToElementsFloor<u32>>::Output;
    let s = ScratchBuffer::<u32, C>::try_new().unwrap();
    assert_eq!(s.capacity(), 4);
    assert!(ValidAlignment::<Const<64>>::VALUE);
}
#[test]
fn allocation_failure_is_fallible()
{
    // This is a valid Rust layout but cannot be backed by an allocation on this host.
    assert!(ScratchBuffer::<u8, Elements<Const<{ isize::MAX as usize }>>>::try_new().is_err());
}
#[test]
fn compile_time_invariants()
{
    let t = trybuild::TestCases::new();
    t.pass("tests/infrastructure/pass/*.rs");
    t.compile_fail("tests/infrastructure/fail/*.rs");
}

#[test]
fn natural_alignment_of_an_overaligned_type_is_supported()
{
    #[repr(align(64))]
    struct CacheAligned(u8);
    let scratch = ScratchBuffer::<CacheAligned, Elements<Const<3>>>::new();
    assert_eq!(scratch.guaranteed_alignment(), 64);
    assert_eq!(scratch.capacity_bytes(), 192);
    assert!(scratch.allocated_bytes() >= 192);
    assert_eq!(scratch.len(), 0);
    let _ = CacheAligned(0).0;
}
