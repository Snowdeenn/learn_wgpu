//! Only a contiguous initialized prefix is representable. Never reserve after new.
use std::collections::TryReserveError;
#[cfg(feature = "scratch-metrics")]
#[derive(Debug, Default, Clone, Copy)]
pub struct Metrics
{
    pub sessions:   usize,
    pub resets:     usize,
    pub high_water: usize,
    pub rejected:   usize,
    pub writes:     usize,
}
pub(super) struct VecStorage<T>
{
    values: Vec<T>,
    #[cfg(feature = "profiling-metrics")]
    peak: usize,
    #[cfg(feature = "scratch-metrics")]
    metrics: Metrics,
}
impl<T> VecStorage<T>
{
    pub(super) fn try_new(capacity: usize) -> Result<Self, TryReserveError>
    {
        let mut values = Vec::new();
        values.try_reserve_exact(capacity)?;
        Ok(Self
            {
                values,
                #[cfg(feature = "profiling-metrics")]
            peak: 0,
                #[cfg(feature = "scratch-metrics")]
            metrics: Metrics::default(),
            })
    }
    pub(super) const fn capacity(&self) -> usize
    {
        self.values.capacity()
    }
    pub(super) const fn len(&self) -> usize
    {
        self.values.len()
    }
    pub(super) const fn slice(&self) -> &[T]
    {
        self.values.as_slice()
    }
    pub(super) const fn slice_mut(&mut self) -> &mut [T]
    {
        self.values.as_mut_slice()
    }
    pub(super) fn truncate(&mut self, n: usize)
    {
        self.values.truncate(n)
    }
    pub(super) fn clear(&mut self)
    {
        crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter, elements, histogram, operation};
            counter::increment(b.scratch_resets, operation(1));
            histogram::observe(b.scratch_capacity, elements(self.capacity() as u64));
            histogram::observe(b.scratch_high_water, elements(self.peak as u64));
        }));
        #[cfg(feature = "profiling-metrics")]
        {
            self.peak = 0;
        }
        self.values.clear();
        #[cfg(feature = "scratch-metrics")]
        {
            self.metrics.resets = self.metrics.resets.saturating_add(1);
        }
    }
    pub(super) fn begin(&mut self)
    {
        self.clear();
        #[cfg(feature = "scratch-metrics")]
        {
            self.metrics.sessions = self.metrics.sessions.saturating_add(1);
        }
    }
    pub(super) fn retain_tail(&mut self, start: usize, mut keep: impl FnMut(&T) -> bool)
    {
        let mut index = 0;
        self
            .values
            .retain(|v|
            {
                let before = index < start;
                index += 1;
                before || keep(v)
            });
    }
    pub(super) fn reject(&mut self)
    {
        crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter, operation};
            counter::increment(b.scratch_rejections, operation(1));
        }));
        #[cfg(feature = "scratch-metrics")]
        {
            self.metrics.rejected = self.metrics.rejected.saturating_add(1);
        }
    }
    pub(super) fn push(&mut self, value: T)
    {
        assert!(
            self.len() < self.capacity(),
            "internal storage capacity invariant"
        );
        self.values.push(value);
        #[cfg(feature = "profiling-metrics")]
        {
            self.peak = self.peak.max(self.len());
        }
        #[cfg(feature = "scratch-metrics")]
        {
            self.metrics.writes     = self.metrics.writes.saturating_add(1);
            self.metrics.high_water = self.metrics.high_water.max(self.values.len());
        }
    }
    #[cfg(feature = "scratch-metrics")]
    pub(super) const fn metrics(&self) -> Metrics
    {
        self.metrics
    }
}
#[cfg(test)]
mod tests
{
    use super::*;
    #[test]
    fn reserve_error_is_returned()
    {
        assert!(VecStorage::<u8>::try_new(usize::MAX).is_err());
    }
}
#[cfg(all(test, feature = "profiling-metrics"))]
#[test]
fn scratch_metrics_observe_peak_and_rejection()
{
    use crate::profiling::{self, metrics};
    let mut session = profiling::create_session(profiling::ProfilingConfig::FULL);
    profiling::with_context(profiling::session_context(&session), ||
        {
            let mut v = VecStorage::try_new(4).unwrap();
            v.push(1);
            v.push(2);
            v.truncate(1);
            v.reject();
            v.clear();
        });
    profiling::publish_current();
    profiling::collect(&mut session);
    let b    = metrics::builtin::catalog().unwrap();
    let snap = metrics::snapshot(&session);
    assert_eq!(snap.histogram(b.scratch_high_water).unwrap().max, Some(2));
    assert_eq!(
        snap.exact_counter(b.scratch_rejections),
        Some(metrics::operation(1))
    );
    assert_eq!(
        snap.exact_counter(b.scratch_resets),
        Some(metrics::operation(1))
    );
}
