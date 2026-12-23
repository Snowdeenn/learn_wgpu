use std::cell::RefCell;
use super::storage::{create_collector, ThreadCollector};

const INITIAL_CAPACITY: usize = 1024;
const MAX_EVENTS:       usize = 16384;

thread_local! {
    static COLLECTOR: RefCell<ThreadCollector> =
        RefCell::new(create_collector(
            INITIAL_CAPACITY,
            MAX_EVENTS,
        ));
}

#[inline]
pub(crate) fn with_collector<R>(f: impl FnOnce(&mut ThreadCollector) -> R,) -> Option<R>
{
    COLLECTOR
        .try_with(|collector|
        {
            let mut collector =
                collector.try_borrow_mut().ok()?;

            Some(f(&mut collector))
        })
        .ok()
        .flatten()
}