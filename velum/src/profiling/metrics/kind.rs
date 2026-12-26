#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetricKind
{
    Counter,
    Gauge,
    Histogram,
}
