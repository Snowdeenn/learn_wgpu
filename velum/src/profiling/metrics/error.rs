use super::kind::MetricKind;
use crate::profiling::metrics::unit::MetricUnitKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetricRegistrationError
{
    ReservedName,
    EmptyName,
    InvalidBounds,

    KindConflict
    {
        existing:  MetricKind,
        requested: MetricKind,
    },

    UnitConflict
    {
        existing:  MetricUnitKind,
        requested: MetricUnitKind,
    },

    DescriptionConflict,

    ConfigurationConflict,

    IdentifierExhausted,

    RegistryPoisoned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricStorageError
{
    StoragePoisoned,
    IdentifierOutOfRange,
}
