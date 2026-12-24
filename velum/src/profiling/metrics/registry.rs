use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

use crate::profiling::metrics::counter::Counter;
use crate::profiling::metrics::descriptor::counter_descriptor;
use crate::profiling::metrics::descriptor::gauge_descriptor;
use crate::profiling::metrics::descriptor::histogram_descriptor;
use crate::profiling::metrics::gauge::Gauge;
use crate::profiling::metrics::histogram::Histogram;

use super::descriptor::MetricDescriptor;
use super::error::MetricRegistrationError;
use super::identity::MetricId;
use super::unit::MetricUnit;

static REGISTRY: OnceLock<RwLock<MetricRegistry>> = OnceLock::new();

fn registry() -> &'static RwLock<MetricRegistry>
{
    REGISTRY.get_or_init(|| RwLock::new(MetricRegistry::default()))
}
pub fn descriptor(id: MetricId) -> Result<Option<Arc<MetricDescriptor>>, MetricRegistrationError>
{
    let registry = registry()
        .read()
        .map_err(|_| MetricRegistrationError::RegistryPoisoned)?;

    Ok(registry.descriptors.get(id.value() as usize).cloned())
}
pub fn find_metric(name: &str) -> Result<Option<MetricId>, MetricRegistrationError>
{
    let registry = registry()
        .read()
        .map_err(|_| MetricRegistrationError::RegistryPoisoned)?;
    Ok(registry.find(name))
}
pub fn registered_metrics() -> Result<Vec<Arc<MetricDescriptor>>, MetricRegistrationError>
{
    let registry = registry()
        .read()
        .map_err(|_| MetricRegistrationError::RegistryPoisoned)?;
    Ok(registry.descriptors.clone())
}

#[derive(Debug, Default)]
pub struct MetricRegistry
{
    descriptors: Vec<Arc<MetricDescriptor>>,
    names:       HashMap<Arc<str>, MetricId>,
}

impl MetricRegistry
{
    pub fn get(&self, id: MetricId) -> Option<&MetricDescriptor>
    {
        self.descriptors.get(id.value() as usize).map(Arc::as_ref)
    }

    pub fn find(&self, name: &str) -> Option<MetricId>
    {
        self.names.get(name).copied()
    }
}

pub(crate) fn register_descriptor(
    registry: &mut MetricRegistry,
    descriptor: MetricDescriptor,
) -> Result<MetricId, MetricRegistrationError>
{
    use MetricRegistrationError::*;

    if descriptor.name().trim().is_empty()
    {
        return Err(EmptyName);
    }

    if let Some(id) = registry.find(descriptor.name())
    {
        let existing = registry.get(id).expect("invalid metric registry invariant");

        validate_compatibility(existing, &descriptor)?;

        return Ok(id);
    }

    let index = u32::try_from(registry.descriptors.len()).map_err(|_| IdentifierExhausted)?;

    let id   = MetricId::new(index);
    let name = Arc::<str>::from(descriptor.name());

    registry.descriptors.push(Arc::new(descriptor));
    registry.names.insert(name, id);

    Ok(id)
}
fn validate_compatibility(
    existing: &MetricDescriptor,
    requested: &MetricDescriptor,
) -> Result<(), MetricRegistrationError>
{
    use MetricRegistrationError::*;

    if existing.kind() != requested.kind()
    {
        return Err(KindConflict
            {
                existing:  existing.kind(),
                requested: requested.kind(),
            });
    }

    if existing.unit()       != requested.unit()
        || existing.concrete != requested.concrete
    {
        return Err(UnitConflict
            {
                existing:  existing.unit(),
                requested: requested.unit(),
            });
    }

    if existing.bounds != requested.bounds
    {
        return Err(ConfigurationConflict);
    }
    if existing.description() != requested.description()
    {
        return Err(DescriptionConflict);
    }

    Ok(())
}
pub(super) fn register_counter<U: MetricUnit>(
    name: impl Into<String>,
    description: impl Into<String>,
) -> Result<Counter<U>, MetricRegistrationError>
{
    let descriptor = counter_descriptor::<U>(name, description);

    let mut registry = registry()
        .write()
        .map_err(|_| MetricRegistrationError::RegistryPoisoned)?;

    let id = register_descriptor(&mut registry, descriptor)?;

    Ok(Counter::new(id))
}
pub(super) fn register_histogram<U: MetricUnit>(
    name: impl Into<String>,
    description: impl Into<String>,
    config: super::HistogramConfig<U>,
) -> Result<Histogram<U>, MetricRegistrationError>
{
    let mut descriptor = histogram_descriptor::<U>(name, description);
    descriptor.bounds = Some(config.validate()?);

    let mut registry = registry()
        .write()
        .map_err(|_| MetricRegistrationError::RegistryPoisoned)?;

    let id = register_descriptor(&mut registry, descriptor)?;

    Ok(Histogram::new(id))
}
pub(super) fn register_gauge<U: MetricUnit>(
    name: impl Into<String>,
    description: impl Into<String>,
) -> Result<Gauge<U>, MetricRegistrationError>
{
    let descriptor = gauge_descriptor::<U>(name, description);

    let mut registry = registry()
        .write()
        .map_err(|_| MetricRegistrationError::RegistryPoisoned)?;

    let id = register_descriptor(&mut registry, descriptor)?;

    Ok(Gauge::new(id))
}
