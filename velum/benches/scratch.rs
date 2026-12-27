//! Dependency-free CPU microbenchmarks using the actual module sources.
#![allow(dead_code, unused_imports)]
use velum::{profiling,record_metric};
#[path = "../src/collections/memory/mod.rs"]
pub mod memory;
#[path = "../src/collections/scratch/mod.rs"]
mod scratch;
#[path = "../src/collections/validation/mod.rs"]
pub mod validation;
use memory::*;
use scratch::ScratchBuffer;
use std::{hint::black_box, time::Instant};
use validation::Const;
const N: usize = 256;
type C = Elements<Const<N>>;
type P = Requirement<C>;
fn measure(name: &str, iterations: usize, mut operation: impl FnMut())
{
    let start = Instant::now();
    for _ in 0..iterations
    {
        operation();
    }
    println!(
        "{name}: {:.1} ns/iteration ({iterations} iterations)",
        start.elapsed().as_nanos() as f64 / iterations as f64
    );
}
fn main()
{
    let iterations = std::env::var("SCRATCH_BENCH_ITERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10000usize);
    assert!(iterations > 0);
    measure("fresh Vec", iterations, ||
        {
            let v: Vec<usize> = (0..black_box(N)).collect();
            black_box(&v);
        });
    let mut v = Vec::with_capacity(N);
    measure("reused Vec", iterations, ||
        {
            v.clear();
            v.extend(0..black_box(N));
            black_box(&v);
        });
    let mut scratch = ScratchBuffer::<usize, C>::new();
    let capacity    = scratch.allocated_capacity();
    measure("bounded individual writes", iterations, ||
        {
            let mut session = scratch.begin::<P>();
            let mut w       = session.bounded::<Const<N>>();
            for i in 0..black_box(N)
            {
                w.try_push(i).unwrap();
            }
            black_box(w.as_slice());
        });
    measure("exact generator", iterations, ||
        {
            let mut session = scratch.begin::<P>();
            let w           = session.exact::<Const<N>>().fill_with(black_box(|i| i));
            black_box(w.as_slice());
        });
    measure("linear block", iterations, ||
        {
            let mut session = scratch.begin::<P>();
            let w = session
                .linear::<Const<N>>()
                .push_block(core::array::from_fn::<_, N, _>(black_box(|i| i)))
                .finish();
            black_box(w.as_slice());
        });
    measure("bounded filtering + compaction", iterations, ||
        {
            let mut session = scratch.begin::<P>();
            let mut w       = session.bounded::<Const<N>>();
            w.try_extend(0..black_box(N)).unwrap();
            w.retain(|x| x % 2 == 0);
            black_box(w.as_slice());
        });
    measure("contiguous block processing", iterations, ||
        {
            let mut session = scratch.begin::<P>();
            let mut w       = session.exact::<Const<N>>().fill_with(black_box(|i| i));
            for block in w.exact_blocks_mut::<8>()
            {
                for value in block
                {
                    *value = black_box(*value).wrapping_add(1);
                }
            }
            black_box(w.as_slice());
        });
    type A = Requirement<Elements<Const<64>>>;
    type Parallel = RepeatConcurrent<A, Const<4>>;
    measure(
        "four scoped threads (creation included)",
        (iterations / 100).max(10),
        ||
        {
            let mut session = scratch.begin::<Parallel>();
            session.run(|root|
                {
                    root.all_concurrent(
                        |i, j| i * 64 + j,
                        |mut all|
                        {
                            let parts = all.partition_exact_mut::<4>();
                            std::thread::scope(|scope|
                                {
                                    for part in parts
                                    {
                                        scope.spawn(move ||
                                            {
                                                for value in part
                                                {
                                                    *value = black_box(*value).wrapping_add(1);
                                                }
                                            });
                                    }
                                });
                            black_box(all.as_slice());
                        },
                    )
                });
        },
    );
    assert_eq!(scratch.allocated_capacity(), capacity);
}
