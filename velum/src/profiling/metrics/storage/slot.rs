use super::counter::CounterStorage;

use super::histogram::HistogramStorage;

#[derive(Debug, Default, Clone)]
pub(crate) enum MetricSlot
{
    #[default]
    Empty,

    Counter(CounterStorage),
    Histogram(Box<HistogramStorage>),
}
