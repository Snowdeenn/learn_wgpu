use std::sync::OnceLock;
use std::time::Instant;

static ORIGIN: OnceLock<Instant> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(u64);

impl Timestamp
{
    pub const fn as_nanos(self) -> u64
    {
        self.0
    }
}

#[inline]
pub fn now() -> Timestamp
{
    let origin = ORIGIN.get_or_init(Instant::now);

    let nanos = origin.elapsed().as_nanos();

    Timestamp(nanos.min(u64::MAX as u128) as u64)
}

#[cfg(all(test, feature = "profiling-cpu"))]
pub(super) fn test_timestamp(nanos: u64) -> Timestamp
{
    Timestamp(nanos)
}
