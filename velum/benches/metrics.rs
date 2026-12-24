use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering},
};
use std::{hint::black_box, time::Instant};
use velum::profiling::{metrics::*, *};
struct CountingAllocator;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;
// SAFETY: all requests, including their original layouts, are forwarded to System.
unsafe impl GlobalAlloc for CountingAllocator
{
    unsafe fn alloc(&self, layout: Layout) -> *mut u8
    {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe
        {
            System.alloc(layout)
        }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout)
    {
        unsafe
        {
            System.dealloc(p, layout)
        }
    }
}
fn measure(name: &str, n: u64, mut f: impl FnMut())
{
    f();
    let start  = Instant::now();
    let before = ALLOCATIONS.load(Ordering::Relaxed);
    for _ in 0..n
    {
        f()
    }
    let ns    = start.elapsed().as_nanos() as f64 / n as f64;
    let alloc = ALLOCATIONS.load(Ordering::Relaxed) - before;
    println!("{name}: {ns:.2} ns/op, {alloc} allocations for {n} iterations");
    if n == 1_000_000
    {
        assert_eq!(alloc, 0)
    }
}
fn main()
{
    let mut s = create_session(ProfilingConfig::FULL);
    let c     = register_counter::<ByteUnit>("bench.counter", "").unwrap();
    let g     = register_gauge::<ByteUnit>("bench.gauge", "").unwrap();
    let h = register_histogram(
        "bench.hist",
        "",
        HistogramConfig::new([1, 4, 16, 64, 256, 1024].map(bytes)),
    )
        .unwrap();
    with_context(session_context(&s), ||
        {
            measure("counter", 1_000_000, ||
                {
                    counter::increment(c, black_box(bytes(1)))
                });
            measure("histogram", 1_000_000, ||
                {
                    histogram::observe(h, black_box(bytes(100)))
                });
            measure("gauge", 1_000_000, ||
                {
                    gauge::increment(g, black_box(bytes(1)))
                });
            measure("publish + collect", 10000, ||
                {
                    counter::increment(c, bytes(1));
                    histogram::observe(h, bytes(1));
                    publish_current();
                    black_box(collect(&mut s));
                });
        });
    assert_eq!(snapshot(&s).counter(c).value().value(), 1_010_002);
}
