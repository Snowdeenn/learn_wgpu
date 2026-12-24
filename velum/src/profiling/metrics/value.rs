use core::marker::PhantomData;

use super::unit::{DurationUnit, OperationUnit};
use crate::collections::memory::{ByteUnit, ElementUnit};
use crate::profiling::metrics::unit::MetricUnit;

#[repr(transparent)]
pub struct Quantity<U: MetricUnit>
{
    value: u64,
    unit:  PhantomData<U>,
}

impl<U: MetricUnit> Copy for Quantity<U>
{
}

impl<U: MetricUnit> Clone for Quantity<U>
{
    fn clone(&self) -> Self
    {
        *self
    }
}

impl<U: MetricUnit> Quantity<U>
{
    pub const fn new(value: u64) -> Self
    {
        Self
        {
            value,
            unit: PhantomData,
        }
    }

    pub const fn value(&self) -> u64
    {
        self.value
    }
}

pub const fn bytes(value: u64) -> Quantity<ByteUnit>
{
    Quantity::new(value)
}

pub const fn elements(value: u64) -> Quantity<ElementUnit>
{
    Quantity::new(value)
}

pub const fn operation(value: u64) -> Quantity<OperationUnit>
{
    Quantity::new(value)
}

pub const fn nanoseconds(value: u64) -> Quantity<DurationUnit>
{
    Quantity::new(value)
}

pub type ByteQuantity = Quantity<ByteUnit>;
pub type ElementQuantity = Quantity<ElementUnit>;
pub type OperationQuantity = Quantity<OperationUnit>;
pub type DurationQuantity = Quantity<DurationUnit>;

pub const fn checked_add<U: MetricUnit>(lhs: Quantity<U>, rhs: Quantity<U>) -> Option<Quantity<U>>
{
    match lhs.value().checked_add(rhs.value())
    {
        Some(value) => Some(Quantity::new(value)),
        None        => None,
    }
}
pub const fn checked_sub<U: MetricUnit>(lhs: Quantity<U>, rhs: Quantity<U>) -> Option<Quantity<U>>
{
    match lhs.value().checked_sub(rhs.value())
    {
        Some(value) => Some(Quantity::new(value)),
        None        => None,
    }
}
pub const fn saturating_add<U: MetricUnit>(lhs: Quantity<U>, rhs: Quantity<U>) -> Quantity<U>
{
    Quantity::new(lhs.value().saturating_add(rhs.value()))
}
pub const fn saturating_sub<U: MetricUnit>(lhs: Quantity<U>, rhs: Quantity<U>) -> Quantity<U>
{
    Quantity::new(lhs.value().saturating_sub(rhs.value()))
}
metric_traits!(Quantity, value);
