#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MetricId(u32);

impl MetricId
{
    pub(crate) const fn new(value: u32) -> Self
    {
        Self(value)
    }
    pub const fn value(&self) -> u32
    {
        self.0
    }
}
