//! Only a contiguous initialized prefix is representable. Never reserve after new.
use std::collections::TryReserveError;
#[cfg(feature = "scratch-metrics")]
#[derive(Debug, Default, Clone, Copy)]
pub struct Metrics {
    pub sessions: usize,
    pub resets: usize,
    pub high_water: usize,
    pub rejected: usize,
    pub writes: usize,
}
pub(super) struct VecStorage<T> {
    values: Vec<T>,
    #[cfg(feature = "scratch-metrics")]
    metrics: Metrics,
}
impl<T> VecStorage<T> {
    pub(super) fn try_new(capacity: usize) -> Result<Self, TryReserveError> {
        let mut values = Vec::new();
        values.try_reserve_exact(capacity)?;
        Ok(Self {
            values,
            #[cfg(feature = "scratch-metrics")]
            metrics: Metrics::default(),
        })
    }
    pub(super) const fn capacity(&self) -> usize {
        self.values.capacity()
    }
    pub(super) const fn len(&self) -> usize {
        self.values.len()
    }
    pub(super) const fn slice(&self) -> &[T] {
        self.values.as_slice()
    }
    pub(super) const fn slice_mut(&mut self) -> &mut [T] {
        self.values.as_mut_slice()
    }
    pub(super) fn truncate(&mut self, n: usize) {
        self.values.truncate(n)
    }
    pub(super) fn clear(&mut self) {
        self.values.clear();
        #[cfg(feature = "scratch-metrics")]
        {
            self.metrics.resets = self.metrics.resets.saturating_add(1);
        }
    }
    pub(super) fn begin(&mut self) {
        self.clear();
        #[cfg(feature = "scratch-metrics")]
        {
            self.metrics.sessions = self.metrics.sessions.saturating_add(1);
        }
    }
    pub(super) fn retain_tail(&mut self, start: usize, mut keep: impl FnMut(&T) -> bool) {
        let mut index = 0;
        self.values.retain(|v| {
            let before = index < start;
            index += 1;
            before || keep(v)
        });
    }
    pub(super) const fn reject(&mut self) {
        #[cfg(feature = "scratch-metrics")]
        {
            self.metrics.rejected = self.metrics.rejected.saturating_add(1);
        }
    }
    pub(super) fn push(&mut self, value: T) {
        assert!(
            self.len() < self.capacity(),
            "internal storage capacity invariant"
        );
        self.values.push(value);
        #[cfg(feature = "scratch-metrics")]
        {
            self.metrics.writes = self.metrics.writes.saturating_add(1);
            self.metrics.high_water = self.metrics.high_water.max(self.values.len());
        }
    }
    #[cfg(feature = "scratch-metrics")]
    pub(super) const fn metrics(&self) -> Metrics {
        self.metrics
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reserve_error_is_returned() {
        assert!(VecStorage::<u8>::try_new(usize::MAX).is_err());
    }
}
