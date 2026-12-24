//! Typed renderer metrics. Ordinary calls evaluate their arguments even when disabled.
//! `velum::record_metric!(...)` also eliminates argument evaluation without profiling-metrics.
//! Without an enabled current context, recording is a no-op. Publish each producer
//! before completing collection. Snapshots only include collected contributions.
//! ```compile_fail
//! use velum::profiling::metrics::*;
//! let h = register_counter::<OperationUnit>("ops","").unwrap();
//! counter::increment(h, bytes(4));
//! ```
//! ```compile_fail
//! use velum::profiling::metrics::*;
//! gauge::set(register_gauge::<DurationUnit>("time","").unwrap(), elements(1));
//! ```
//! ```compile_fail
//! use velum::profiling::metrics::*;
//! let h = register_histogram("time","",HistogramConfig::new([nanoseconds(1)])).unwrap();
//! histogram::observe(h, bytes(1));
//! ```
// Deriving these traits would impose unrelated bounds on public unit markers.
macro_rules! metric_traits {
    ($ty:ident,$field:ident) => {
        impl<U: MetricUnit> std::fmt::Debug for $ty<U> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple(stringify!($ty)).field(&self.$field).finish()
            }
        }
        impl<U: MetricUnit> PartialEq for $ty<U> {
            fn eq(&self, other: &Self) -> bool {
                self.$field == other.$field
            }
        }
        impl<U: MetricUnit> Eq for $ty<U> {}
        impl<U: MetricUnit> std::hash::Hash for $ty<U> {
            fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
                std::hash::Hash::hash(&self.$field, state)
            }
        }
    };
}
pub mod builtin;
pub mod counter;
mod descriptor;
mod error;
pub mod gauge;
pub mod histogram;
mod identity;
mod kind;
pub(crate) mod local;
mod registry;
mod snapshot;
mod storage;
pub mod unit;
mod value;
pub use registry::{descriptor, find_metric, registered_metrics};
pub use {
    counter::Counter,
    descriptor::MetricDescriptor,
    error::*,
    gauge::Gauge,
    histogram::{Histogram, HistogramConfig},
    identity::MetricId,
    kind::MetricKind,
    snapshot::*,
    unit::*,
    value::*,
};
fn custom_name(name: impl Into<String>) -> Result<String, MetricRegistrationError>
{
    let name = name.into();
    if name.starts_with("velum.")
    {
        return Err(MetricRegistrationError::ReservedName);
    }
    Ok(name)
}
pub fn register_counter<U: MetricUnit>(
    name: impl Into<String>,
    description: impl Into<String>,
) -> Result<Counter<U>, MetricRegistrationError>
{
    registry::register_counter(custom_name(name)?, description)
}
pub fn register_gauge<U: MetricUnit>(
    name: impl Into<String>,
    description: impl Into<String>,
) -> Result<Gauge<U>, MetricRegistrationError>
{
    registry::register_gauge(custom_name(name)?, description)
}
pub fn register_histogram<U: MetricUnit>(
    name: impl Into<String>,
    description: impl Into<String>,
    config: HistogramConfig<U>,
) -> Result<Histogram<U>, MetricRegistrationError>
{
    registry::register_histogram(custom_name(name)?, description, config)
}
pub use crate::memory::{ByteUnit, ElementUnit};

#[cfg(feature = "profiling-metrics")]
#[macro_export]
macro_rules! record_metric {
    ($e:expr $(,)?) => {{
        if $crate::profiling::current_context().is_some_and(|c| c.config().metrics) {
            $e;
        }
    }};
}
#[cfg(not(feature = "profiling-metrics"))]
#[macro_export]
macro_rules! record_metric {
    ($e:expr $(,)?) => {{}};
}
pub use storage::{CounterValue, HistogramSample};
#[cfg(test)]
mod tests;
