use std::sync::{Arc, RwLock};

use super::MetricId;
use super::gauge::SharedGaugeStorage;
use crate::profiling::metrics::error::MetricStorageError;

#[derive(Debug, Default)]
pub(crate) struct SharedMetricStorage
{
    pub(in crate::profiling::metrics) gauges: RwLock<Vec<Option<Arc<SharedGaugeStorage>>>>,
}

pub(crate) fn ensure_gauge(
    storage: &SharedMetricStorage,
    id: MetricId,
) -> Result<Arc<SharedGaugeStorage>, MetricStorageError>
{
    if let Some(gauge) = get_gauge(storage, id)?
    {
        return Ok(gauge);
    }

    let mut gauges = storage
        .gauges
        .write()
        .map_err(|_| MetricStorageError::StoragePoisoned)?;

    let index = id.value() as usize;

    if index >= gauges.len()
    {
        let len = index
            .checked_add(1)
            .ok_or(MetricStorageError::IdentifierOutOfRange)?;

        gauges.resize_with(len, || None);
    }

    let gauge = gauges[index].get_or_insert_with(|| Arc::new(SharedGaugeStorage::new()));

    Ok(Arc::clone(gauge))
}
pub(crate) fn get_gauge(
    storage: &SharedMetricStorage,
    id: MetricId,
) -> Result<Option<Arc<SharedGaugeStorage>>, MetricStorageError>
{
    let gauges = storage
        .gauges
        .read()
        .map_err(|_| MetricStorageError::StoragePoisoned)?;

    Ok(gauges
        .get(id.value() as usize)
        .and_then(Option::as_ref)
        .cloned())
}
