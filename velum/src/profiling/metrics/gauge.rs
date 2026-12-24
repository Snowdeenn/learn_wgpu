use core::marker::PhantomData;

use super::identity::MetricId;
use super::storage::{GaugeStorage, gauge};
use super::unit::MetricUnit;

use super::Quantity;

#[repr(transparent)]
pub struct Gauge<U: MetricUnit>
{
    id:   MetricId,
    unit: PhantomData<U>,
}

impl<U: MetricUnit> Gauge<U>
{
    pub(crate) const fn new(id: MetricId) -> Self
    {
        Self
        {
            id,
            unit: PhantomData,
        }
    }

    pub const fn id(&self) -> MetricId
    {
        self.id
    }
}

impl<U: MetricUnit> Clone for Gauge<U>
{
    fn clone(&self) -> Self
    {
        *self
    }
}
impl<U: MetricUnit> Copy for Gauge<U>
{
}

pub struct GaugeValue<U: MetricUnit>
{
    value:       Option<Quantity<U>>,
    overflowed:  bool,
    underflowed: bool,
}

impl<U: MetricUnit> GaugeValue<U>
{
    pub const fn value(&self) -> Option<Quantity<U>>
    {
        self.value
    }

    pub const fn is_initialized(&self) -> bool
    {
        self.value.is_some()
    }

    pub const fn has_overflowed(&self) -> bool
    {
        self.overflowed
    }

    pub const fn has_underflowed(&self) -> bool
    {
        self.underflowed
    }

    pub const fn is_exact(&self) -> bool
    {
        self.is_initialized() && !self.overflowed && !self.underflowed
    }
}

pub(super) fn gauge_value<U: MetricUnit>(state: GaugeStorage) -> GaugeValue<U>
{
    GaugeValue
    {
        value:       state.value.map(Quantity::new),
        overflowed:  state.overflowed,
        underflowed: state.underflowed,
    }
}
pub fn set<U: MetricUnit>(handle: Gauge<U>, amount: Quantity<U>)
{
    super::local::gauge(handle.id(), |s| gauge::set_atomic(s, amount.value()));
}
pub fn increment<U: MetricUnit>(handle: Gauge<U>, amount: Quantity<U>)
{
    super::local::gauge(handle.id(), |s| gauge::add_atomic(s, amount.value()));
}
pub fn decrement<U: MetricUnit>(handle: Gauge<U>, amount: Quantity<U>)
{
    super::local::gauge(handle.id(), |s| gauge::sub_atomic(s, amount.value()));
}
metric_traits!(Gauge, id);
