use super::identity::MetricId;
use super::unit::MetricUnit;
use core::marker::PhantomData;

#[repr(transparent)]
pub struct Histogram<U: MetricUnit>
{
    id:   MetricId,
    unit: PhantomData<U>,
}

impl<U: MetricUnit> Histogram<U>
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
impl<U: MetricUnit> Copy for Histogram<U>
{
}
impl<U: MetricUnit> Clone for Histogram<U>
{
    fn clone(&self) -> Self
    {
        *self
    }
}

/// Inclusive upper bounds. One through 255 bounds give 2 through 256 disjoint buckets.
pub struct HistogramConfig<U: MetricUnit>(std::sync::Arc<[u64]>, PhantomData<U>);
impl<U: MetricUnit> Clone for HistogramConfig<U>
{
    fn clone(&self) -> Self
    {
        Self(self.0.clone(), PhantomData)
    }
}
impl<U: MetricUnit> HistogramConfig<U>
{
    pub fn new(bounds: impl IntoIterator<Item = super::Quantity<U>>) -> Self
    {
        Self(
            bounds.into_iter().take(256).map(|v| v.value()).collect(),
            PhantomData,
        )
    }
    pub(super) fn validate(self) -> Result<std::sync::Arc<[u64]>, super::MetricRegistrationError>
    {
        if self.0.is_empty()
            || self.0.len() > 255
            || self.0.windows(2).any(|p| p[0] >= p[1])
        {
            return Err(super::MetricRegistrationError::InvalidBounds);
        }
        Ok(self.0)
    }
}
pub fn observe<U: MetricUnit>(handle: Histogram<U>, value: super::Quantity<U>)
{
    super::local::record(|s| super::storage::observe(s, handle.id(), value.value()));
}
metric_traits!(Histogram, id);
