use super::{
    storage::{self, MetricSlot, MetricStorage},
    *,
};
use crate::profiling::{FrameId, ProfilingSession, SessionId};
use std::{sync::Arc, time::Instant};
pub use storage::{GaugeStorage as GaugeSample, counter::CounterStorage as CounterSample};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Quality
{
    pub lost_partitions: u64,
    pub partial:         bool,
    pub saturated:       bool,
    pub unavailable:     bool,
}
impl Quality
{
    pub fn is_exact(self) -> bool
    {
        self == Self::default()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View
{
    Session,
    Outside,
    Frame(FrameId),
    Delta,
}
#[derive(Debug, Clone)]
pub struct MetricSnapshot
{
    session: SessionId,
    view:    View,
    at:      Instant,
    since:   Option<Instant>,
    data:    MetricStorage,
    gauges:  Arc<[Option<GaugeSample>]>,
    quality: Quality,
}
#[derive(Debug)]
pub enum MetricValue<'a>
{
    Counter(&'a CounterSample),
    Gauge(&'a GaugeSample),
    Histogram(&'a HistogramSample),
}
#[derive(Debug)]
pub struct MetricSample<'a>
{
    pub id:      MetricId,
    pub value:   MetricValue<'a>,
    pub quality: Quality,
}
impl MetricSnapshot
{
    pub fn session(&self) -> SessionId
    {
        self.session
    }
    pub fn view(&self) -> View
    {
        self.view
    }
    pub fn period_start(&self) -> Option<Instant>
    {
        self.since
    }
    pub fn captured_at(&self) -> Instant
    {
        self.at
    }
    /// Collection quality. Individual samples additionally report arithmetic saturation.

    pub fn quality(&self) -> Quality
    {
        self.quality
    }
    pub fn exact_counter<U: MetricUnit>(&self, h: Counter<U>) -> Option<Quantity<U>>
    {
        let v = self.counter(h);
        (self.quality.is_exact() && !v.is_saturated()).then(|| v.value())
    }
    pub fn counter<U: MetricUnit>(&self, h: Counter<U>) -> CounterValue<U>
    {
        storage::counter::read_counter(&self.data, h)
    }
    pub fn gauge<U: MetricUnit>(&self, h: Gauge<U>) -> gauge::GaugeValue<U>
    {
        gauge::gauge_value(
            self
                .gauges
                .get(h.id().value() as usize)
                .copied()
                .flatten()
                .unwrap_or_default(),
        )
    }
    /// No sample means no observations. Reading never creates a slot.

    pub fn histogram<U: MetricUnit>(&self, h: Histogram<U>) -> Option<&HistogramSample>
    {
        match self.data.get(h.id())
        {
            Some(MetricSlot::Histogram(v)) => Some(v),
            _                              => None,
        }
    }
    pub fn sample(&self, id: MetricId) -> Option<MetricSample<'_>>
    {
        let (value, saturated) = match self.data.get(id)
        {
            Some(MetricSlot::Counter(v))   => (MetricValue::Counter(v), v.saturated),
            Some(MetricSlot::Histogram(v)) => (MetricValue::Histogram(v), v.saturated),
            _ =>
            {
                let v = self.gauges.get(id.value() as usize)?.as_ref()?;
                (MetricValue::Gauge(v), v.overflowed || v.underflowed)
            }
        };
        let unavailable = self.quality.unavailable
                          || (self.view
                          == View::Delta
                          && saturated
                          && !matches!(value, MetricValue::Gauge(_)));
        Some(MetricSample
            {
                id,
                value,
                quality: Quality
                {
                    saturated,
                    unavailable,
                    ..self.quality
                },
            })
    }
    pub fn samples(&self) -> impl Iterator<Item = MetricSample<'_>>
    {
        (0..self.data.len().max(self.gauges.len())).filter_map(|i| self.sample(MetricId::new(i as u32)))
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum DeltaError
{
    DifferentSessions,
    IncompatibleViews,
    Inconsistent,
    IncompatibleBounds,
}
/// Differences of collected contributions. Gauges retain their final reading.
/// Saturated differences are unavailable and must not be interpreted numerically.
pub fn delta(before: &MetricSnapshot, after: &MetricSnapshot,) -> Result<MetricSnapshot, DeltaError>
{
    if before.session != after.session
    {
        return Err(DeltaError::DifferentSessions);
    }
    if before.view != after.view
        || !matches!(after.view, View::Session | View::Outside)
    {
        return Err(DeltaError::IncompatibleViews);
    }
    if before.at > after.at
    {
        return Err(DeltaError::Inconsistent);
    }
    let mut out = after.clone();
    out.view             = View::Delta;
    out.since            = Some(before.at);
    out.quality.partial |= before.quality.partial;
    out.quality.lost_partitions = after
        .quality
        .lost_partitions
        .saturating_sub(before.quality.lost_partitions);
    out.quality.unavailable |= before.quality.unavailable;
    if before.data.len() > out.data.len()
    {
        return Err(DeltaError::Inconsistent);
    }
    for (i, d) in out.data.slots.iter_mut().enumerate()
    {
        let b = before.data.slots.get(i).unwrap_or(&MetricSlot::Empty);
        match (d, b)
        {
            (MetricSlot::Counter(a), MetricSlot::Counter(b)) =>
            {
                a.saturated |= b.saturated;
                a.value = a
                    .value
                    .checked_sub(b.value)
                    .ok_or(DeltaError::Inconsistent)?;
            }
            (MetricSlot::Histogram(a), MetricSlot::Histogram(b)) =>
            {
                if a.bounds() != b.bounds()
                {
                    return Err(DeltaError::IncompatibleBounds);
                }
                a.saturated |= b.saturated;
                a.min        = None;
                a.max        = None;
                a.count = a
                    .count
                    .checked_sub(b.count)
                    .ok_or(DeltaError::Inconsistent)?;
                a.sum = a.sum.checked_sub(b.sum).ok_or(DeltaError::Inconsistent)?;
                for (x, y) in a.buckets.iter_mut().zip(b.buckets.iter())
                {
                    *x = x.checked_sub(*y).ok_or(DeltaError::Inconsistent)?
                }
            }
            (MetricSlot::Histogram(a), MetricSlot::Empty) =>
            {
                a.min = None;
                a.max = None;
            }
            (_, MetricSlot::Empty) =>
            {
            }
            _ => return Err(DeltaError::Inconsistent),
        }
    }
    Ok(out)
}

#[derive(Default)]
pub(crate) struct Totals
{
    #[cfg(feature = "profiling-metrics")]
    pub(crate) owner:      Option<std::sync::Weak<crate::backend::context::ContextInner>>,
    pub(crate) cumulative: MetricStorage,
    pub(crate) outside:    MetricStorage,
}
#[derive(Default)]
pub(crate) struct Pending
{
    pub(crate) data:     MetricStorage,
    pub(crate) captured: Option<MetricSnapshot>,
}
pub(crate) fn merge(target: &mut MetricStorage, source: &MetricStorage) -> bool
{
    storage::merge(target, source)
}
pub(crate) fn enabled(s: &ProfilingSession) -> bool
{
    cfg!(feature = "profiling-metrics") && s.config().metrics
}
/// Atomic gauge reads are individually coherent, not a simultaneous transaction.
fn capture(s: &ProfilingSession, view: View, data: MetricStorage, progress: &local::Progress,) -> MetricSnapshot
{
    let mut quality = Quality
    {
        partial:         progress.partial(),
        lost_partitions: progress.losses(),
        unavailable:     !enabled(s),
        saturated:       false,
    };
    let gauges: Vec<_> = if view == View::Outside
        || quality.unavailable
    {
        Vec::new()
    }
    else
    {
        match s.inbox.metrics.storage.gauges.read()
        {
            Ok(list) => list
                .iter()
                .map(|g| g.as_ref().map(|g| storage::gauge::load(g)))
                .collect(),
            Err(_) =>
            {
                quality.partial = true;
                Vec::new()
            }
        }
    };
    #[cfg(feature = "profiling-metrics")]
    let mut gauges = gauges;
    #[cfg(feature = "profiling-metrics")]
    if enabled(s)
        && view != View::Outside
        && !builtin::structural(s, |id, v|
        {
            let i = id.value() as usize;
            if gauges.len() <= i
            {
                gauges.resize(i + 1, None)
            }
            let mut state = GaugeSample::default();
            storage::gauge::set(&mut state, v, storage::gauge::MAX_GAUGE_VALUE);
            gauges[i] = Some(state);
        })
    {
        quality.partial = true
    }
    MetricSnapshot
    {
        session: s.id(),
        view,
        at:    Instant::now(),
        since: None,
        data,
        gauges: gauges.into(),
        quality,
    }
}
pub fn snapshot(s: &ProfilingSession) -> MetricSnapshot
{
    capture(
        s,
        View::Session,
        s.metrics.cumulative.clone(),
        &s.inbox.metrics.total,
    )
}
/// Outside contributions exclude session-wide gauges.
pub fn outside_snapshot(s: &ProfilingSession) -> MetricSnapshot
{
    capture(
        s,
        View::Outside,
        s.metrics.outside.clone(),
        &s.inbox.metrics.outside,
    )
}
pub(crate) fn capture_frame(s: &ProfilingSession, id: FrameId, data: MetricStorage,) -> MetricSnapshot
{
    let progress = local::seal(&s.inbox.metrics, id).unwrap_or_default();
    capture(s, View::Frame(id), data, &progress)
}
#[cfg(feature = "profiling")]
pub fn context_snapshot(context: &crate::backend::context::Context) -> Option<MetricSnapshot>
{
    context
        .profiling
        .lock()
        .ok()?
        .session
        .as_ref()
        .map(snapshot)
}
