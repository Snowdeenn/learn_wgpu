use crate::profiling::metrics::{
    kind::MetricKind,
    unit::{MetricUnit, MetricUnitKind},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricDescriptor
{
    pub(super) concrete: core::any::TypeId,
    pub(super) bounds:   Option<std::sync::Arc<[u64]>>,
    name:                String,
    description:         String,
    kind:                MetricKind,
    unit:                MetricUnitKind,
}

impl MetricDescriptor
{
    pub fn bounds(&self) -> Option<&[u64]>
    {
        self.bounds.as_deref()
    }
    pub fn name(&self) -> &str
    {
        &self.name
    }

    pub fn description(&self) -> &str
    {
        &self.description
    }

    pub const fn kind(&self) -> MetricKind
    {
        self.kind
    }

    pub const fn unit(&self) -> MetricUnitKind
    {
        self.unit
    }
}

pub fn counter_descriptor<U: MetricUnit>(name: impl Into<String>, description: impl Into<String>,) -> MetricDescriptor
{
    MetricDescriptor
    {
        concrete:    core::any::TypeId::of::<U>(),
        bounds:      None,
        name:        name.into(),
        description: description.into(),
        kind:        MetricKind::Counter,
        unit:        U::KIND,
    }
}
pub fn gauge_descriptor<U: MetricUnit>(name: impl Into<String>, description: impl Into<String>,) -> MetricDescriptor
{
    MetricDescriptor
    {
        concrete:    core::any::TypeId::of::<U>(),
        bounds:      None,
        name:        name.into(),
        description: description.into(),
        kind:        MetricKind::Gauge,
        unit:        U::KIND,
    }
}
pub fn histogram_descriptor<U: MetricUnit>(name: impl Into<String>, description: impl Into<String>,) -> MetricDescriptor
{
    MetricDescriptor
    {
        concrete:    core::any::TypeId::of::<U>(),
        bounds:      None,
        name:        name.into(),
        description: description.into(),
        kind:        MetricKind::Histogram,
        unit:        U::KIND,
    }
}
