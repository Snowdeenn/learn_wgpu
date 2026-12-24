use std::sync::Arc;
#[derive(Clone, Debug)]
pub struct HistogramSample
{
    pub(super) bounds: Arc<[u64]>,
    pub buckets:       Box<[u64]>,
    pub count:         u64,
    pub sum:           u128,
    pub min:           Option<u64>,
    pub max:           Option<u64>,
    pub saturated:     bool,
}
pub(crate) type HistogramStorage = HistogramSample;
impl HistogramSample
{
    pub fn bounds(&self) -> &[u64]
    {
        &self.bounds
    }
    pub fn mean(&self) -> Option<f64>
    {
        (self.count != 0 && !self.saturated).then(|| self.sum as f64 / self.count as f64)
    }
    /// Nearest-rank estimate, (exclusive lower bound, inclusive upper bound).

    /// None at either end denotes an open-ended bucket.

    pub fn percentile_interval(&self, percent: u8) -> Option<(Option<u64>, Option<u64>)>
    {
        if self.saturated
            || self.count == 0
            || percent > 100
        {
            return None;
        }
        let mut rank = (u128::from(self.count) * u128::from(percent))
            .div_ceil(100)
            .max(1);
        for (i, &n) in self.buckets.iter().enumerate()
        {
            if rank <= n as u128
            {
                return Some((
                    i.checked_sub(1).map(|k| self.bounds[k]),
                    self.bounds.get(i).copied(),
                ));
            }
            rank -= n as u128;
        }
        None
    }
}
pub(in crate::profiling::metrics) fn create(bounds: Arc<[u64]>) -> HistogramStorage
{
    HistogramStorage
    {
        buckets: vec![0; bounds.len() + 1].into_boxed_slice(),
        bounds,
        count:     0,
        sum:       0,
        min:       None,
        max:       None,
        saturated: false,
    }
}
fn add(h: &mut HistogramStorage, i: usize, n: u64)
{
    h.saturated |= h.buckets[i].checked_add(n).is_none();
    h.buckets[i] = h.buckets[i].saturating_add(n);
}
fn totals(h: &mut HistogramStorage, n: u64, sum: u128, min: Option<u64>, max: Option<u64>)
{
    h.saturated |= h.count.checked_add(n).is_none() || h.sum.checked_add(sum).is_none();
    h.count      = h.count.saturating_add(n);
    h.sum        = h.sum.saturating_add(sum);
    h.min        = h.min.into_iter().chain(min).min();
    h.max        = h.max.max(max);
}
pub(in crate::profiling::metrics) fn observe(h: &mut HistogramStorage, v: u64)
{
    let i = h.bounds.partition_point(|&b| b < v);
    add(h, i, 1);
    totals(h, 1, v as u128, Some(v), Some(v));
}
pub(in crate::profiling::metrics) fn merge(h: &mut HistogramStorage, other: &HistogramStorage,) -> bool
{
    if h.bounds != other.bounds
    {
        return false;
    }
    for (i, &n) in other.buckets.iter().enumerate()
    {
        add(h, i, n)
    }
    totals(h, other.count, other.sum, other.min, other.max);
    h.saturated |= other.saturated;
    true
}
pub(in crate::profiling::metrics) fn take(h: &mut HistogramStorage) -> HistogramStorage
{
    let result = h.clone();
    h.buckets.fill(0);
    h.count     = 0;
    h.sum       = 0;
    h.min       = None;
    h.max       = None;
    h.saturated = false;
    result
}
