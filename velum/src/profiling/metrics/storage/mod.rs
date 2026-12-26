pub(super) mod counter;
pub(super) mod gauge;
pub(super) mod histogram;
mod shared;
mod slot;

use counter::CounterStorage;
pub use gauge::GaugeStorage;
pub(crate) use gauge::SharedGaugeStorage;
pub(crate) use shared::{SharedMetricStorage, ensure_gauge};
pub(super) use slot::MetricSlot;

use crate::profiling::metrics::identity::MetricId;

#[derive(Debug, Default, Clone)]
pub(crate) struct MetricStorage
{
    pub(super) slots: Vec<MetricSlot>,
}

impl MetricStorage
{
    pub fn len(&self) -> usize
    {
        self.slots.len()
    }

    pub fn get(&self, id: MetricId) -> Option<&MetricSlot>
    {
        self.slots.get(id.value() as usize)
    }
}
pub(crate) fn ensure_slot(storage: &mut MetricStorage, id: MetricId) -> &mut MetricSlot
{
    let index = id.value() as usize;

    if index >= storage.slots.len()
    {
        storage.slots.resize_with(index + 1, MetricSlot::default);
    }

    &mut storage.slots[index]
}
pub(crate) fn counter_slot(storage: &mut MetricStorage, id: MetricId) -> &mut CounterStorage
{
    let slot = ensure_slot(storage, id);

    if matches!(slot, MetricSlot::Empty)
    {
        *slot = MetricSlot::Counter(CounterStorage::default());
    }

    match slot
    {
        MetricSlot::Counter(counter) => counter,

        _ => unreachable!("metric storage kind mismatch"),
    }
}
pub use counter::CounterValue;
pub use histogram::HistogramSample;
pub(super) fn observe(s: &mut MetricStorage, id: MetricId, value: u64) -> bool
{
    let slot = ensure_slot(s, id);
    if matches!(slot, MetricSlot::Empty)
    {
        let Some(bounds) = super::descriptor(id)
            .ok()
            .flatten()
            .and_then(|d| d.bounds.clone())
        else
        {
            return false;
        };
        *slot = MetricSlot::Histogram(Box::new(histogram::create(bounds)));
    }
    if let MetricSlot::Histogram(h) = slot
    {
        histogram::observe(h, value);
        return true;
    }
    false
}
pub(super) fn merge(s: &mut MetricStorage, other: &MetricStorage) -> bool
{
    for (i, src) in other.slots.iter().enumerate()
    {
        if matches!(src, MetricSlot::Empty)
        {
            continue;
        }
        let dst = ensure_slot(s, MetricId::new(i as u32));
        match (dst, src)
        {
            (d @ MetricSlot::Empty, v)                       => *d = v.clone(),
            (MetricSlot::Counter(a), MetricSlot::Counter(b)) => counter::merge(a, *b),
            (MetricSlot::Histogram(a), MetricSlot::Histogram(b)) =>
            {
                if !histogram::merge(a, b)
                {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}
pub(super) fn extract(s: &mut MetricStorage) -> MetricStorage
{
    MetricStorage
    {
        slots: s
            .slots
            .iter_mut()
            .map(|slot| match slot
            {
                MetricSlot::Counter(c) if c.value != 0 => MetricSlot::Counter(counter::take(c)),
                MetricSlot::Histogram(h) if h.count != 0 =>
                {
                    MetricSlot::Histogram(Box::new(histogram::take(h)))
                }
                _ => MetricSlot::Empty,
            })
            .collect(),
    }
}
