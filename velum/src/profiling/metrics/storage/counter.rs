use super::MetricStorage;
use super::counter_slot;
use super::slot::MetricSlot;

use crate::profiling::metrics::Quantity;
use crate::profiling::metrics::counter::Counter;
use crate::profiling::metrics::unit::MetricUnit;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CounterStorage
{
    pub value:     u64,
    pub saturated: bool,
}
pub(crate) fn add(storage: &mut CounterStorage, amount: u64)
{
    match storage.value.checked_add(amount)
    {
        Some(value) =>
        {
            storage.value = value;
        }

        None =>
        {
            storage.value     = u64::MAX;
            storage.saturated = true;
        }
    }
}
pub(crate) fn increment_in<U: MetricUnit>(storage: &mut MetricStorage, counter: Counter<U>, amount: Quantity<U>,)
{
    if amount.value() == 0
    {
        return;
    }

    let slot = counter_slot(storage, counter.id());

    add(slot, amount.value());
}

pub struct CounterValue<U: MetricUnit>
{
    value:     Quantity<U>,
    saturated: bool,
}

impl<U: MetricUnit> CounterValue<U>
{
    pub const fn value(&self) -> Quantity<U>
    {
        self.value
    }

    pub const fn is_saturated(&self) -> bool
    {
        self.saturated
    }
}

pub(crate) fn read_counter<U: MetricUnit>(storage: &MetricStorage, counter: Counter<U>,) -> CounterValue<U>
{
    let (value, saturated) = match storage.get(counter.id())
    {
        Some(MetricSlot::Counter(slot)) => (slot.value, slot.saturated),

        Some(MetricSlot::Empty) | None => (0, false),

        _ => unreachable!("metric storage kind mismatch"),
    };

    CounterValue
    {
        value: Quantity::new(value),
        saturated,
    }
}
pub(crate) fn merge(target: &mut CounterStorage, source: CounterStorage)
{
    add(target, source.value);

    target.saturated |= source.saturated;
}
pub(crate) fn take(storage: &mut CounterStorage) -> CounterStorage
{
    core::mem::take(storage)
}
