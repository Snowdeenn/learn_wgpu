use crate::memory::{AlignmentUnit, ByteOffsetUnit, ByteUnit, ElementOffsetUnit, ElementUnit};

pub struct OperationUnit;
pub struct DurationUnit;
pub struct UnitLess;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetricUnitKind
{
    Bytes,
    Elements,
    Operation,
    Nanosecondes,
    Unitless,
}

pub trait MetricUnit: 'static
{
    const KIND: MetricUnitKind;
}

impl MetricUnit for ByteUnit
{
    const KIND: MetricUnitKind = MetricUnitKind::Bytes;
}

impl MetricUnit for ElementUnit
{
    const KIND: MetricUnitKind = MetricUnitKind::Elements;
}

impl MetricUnit for AlignmentUnit
{
    const KIND: MetricUnitKind = MetricUnitKind::Bytes;
}

impl MetricUnit for ByteOffsetUnit
{
    const KIND: MetricUnitKind = MetricUnitKind::Bytes;
}

impl MetricUnit for ElementOffsetUnit
{
    const KIND: MetricUnitKind = MetricUnitKind::Elements;
}

impl MetricUnit for OperationUnit
{
    const KIND: MetricUnitKind = MetricUnitKind::Operation;
}

impl MetricUnit for DurationUnit
{
    const KIND: MetricUnitKind = MetricUnitKind::Nanosecondes;
}

impl MetricUnit for UnitLess
{
    const KIND: MetricUnitKind = MetricUnitKind::Unitless;
}
