use super::identity::MetricId;
use super::unit::MetricUnit;
use core::marker::PhantomData;

#[repr(transparent)]
pub struct Counter<U: MetricUnit>
{
    id:   MetricId,
    unit: PhantomData<U>,
}

impl<U: MetricUnit> Counter<U>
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
impl<U: MetricUnit> Copy for Counter<U>
{
}
impl<U: MetricUnit> Clone for Counter<U>
{
    fn clone(&self) -> Self
    {
        *self
    }
}
pub fn increment<U: MetricUnit>(handle: Counter<U>, amount: super::Quantity<U>)
{
    if amount.value() != 0
    {
        super::local::record(|s|
            {
                super::storage::counter::increment_in(s, handle, amount);
                true
            });
    }
}
metric_traits!(Counter, id);
