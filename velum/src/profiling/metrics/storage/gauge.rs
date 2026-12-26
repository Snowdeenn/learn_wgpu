#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GaugeStorage
{
    pub value:       Option<u64>,
    pub overflowed:  bool,
    pub underflowed: bool,
}
pub(crate) fn set(storage: &mut GaugeStorage, value: u64, max: u64)
{
    storage.value       = Some(value.min(max));
    storage.overflowed  = value > max;
    storage.underflowed = false;
}
pub(crate) fn add(storage: &mut GaugeStorage, amount: u64, max: u64)
{
    let current = storage.value.unwrap_or(0);

    match current.checked_add(amount)
    {
        Some(value) if value <= max =>
        {
            storage.value = Some(value);
        }

        _ =>
        {
            storage.value      = Some(max);
            storage.overflowed = true;
        }
    }
}
pub(crate) fn sub(storage: &mut GaugeStorage, amount: u64)
{
    let current = storage.value.unwrap_or(0);

    match current.checked_sub(amount)
    {
        Some(value) =>
        {
            storage.value = Some(value);
        }

        None =>
        {
            storage.value       = Some(0);
            storage.underflowed = true;
        }
    }
}

const INITIALIZED_BIT:            u64 = 1 << 61;
const OVERFLOWED_BIT:             u64 = 1 << 62;
const UNDERFLOWED_BIT:            u64 = 1 << 63;
pub(crate) const MAX_GAUGE_VALUE: u64 = (1 << 61) - 1;

fn encode(state: GaugeStorage) -> u64
{
    let mut encoded = 0;

    if let Some(value) = state.value
    {
        assert!(value <= MAX_GAUGE_VALUE);

        encoded |= value;
        encoded |= INITIALIZED_BIT;
    }

    if state.overflowed
    {
        encoded |= OVERFLOWED_BIT;
    }

    if state.underflowed
    {
        encoded |= UNDERFLOWED_BIT;
    }

    encoded
}
fn decode(encoded: u64) -> GaugeStorage
{
    let initialized = encoded & INITIALIZED_BIT != 0;

    GaugeStorage
    {
        value: if initialized
        {
            Some(encoded & MAX_GAUGE_VALUE)
        }
        else
        {
            None
        },

        overflowed: encoded & OVERFLOWED_BIT != 0,

        underflowed: encoded & UNDERFLOWED_BIT != 0,
    }
}
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug)]
pub(crate) struct SharedGaugeStorage
{
    state: AtomicU64,
}

impl SharedGaugeStorage
{
    pub(crate) const fn new() -> Self
    {
        Self
        {
            state: AtomicU64::new(0),
        }
    }
}

pub(crate) fn load(storage: &SharedGaugeStorage) -> GaugeStorage
{
    let encoded = storage.state.load(Ordering::Relaxed);

    decode(encoded)
}
/// The retrying CAS only synchronizes the packed value. It is not wait-free.
fn update(storage: &SharedGaugeStorage, operation: impl Fn(&mut GaugeStorage))
{
    let _ = storage
        .state
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |encoded|
        {
            let mut state = decode(encoded);

            operation(&mut state);

            Some(encode(state))
        });
}
pub(crate) fn set_atomic(storage: &SharedGaugeStorage, value: u64)
{
    let mut state = GaugeStorage::default();

    super::gauge::set(&mut state, value, MAX_GAUGE_VALUE);

    storage.state.store(encode(state), Ordering::Relaxed);
}
pub(crate) fn add_atomic(storage: &SharedGaugeStorage, amount: u64)
{
    update(storage, |state|
        {
            super::gauge::add(state, amount, MAX_GAUGE_VALUE);
        });
}
pub(crate) fn sub_atomic(storage: &SharedGaugeStorage, amount: u64)
{
    update(storage, |state|
        {
            super::gauge::sub(state, amount);
        });
}

impl Default for SharedGaugeStorage
{
    fn default() -> Self
    {
        Self::new()
    }
}
