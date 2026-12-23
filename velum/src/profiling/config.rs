#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfilingConfig
{
    pub cpu:     bool,
    pub gpu:     bool,
    pub metrics: bool,
}

impl ProfilingConfig
{
    pub const DISABLED: Self = Self
    {
        cpu:     false,
        gpu:     false,
        metrics: false,
    };

    pub const FULL: Self = Self
    {
        cpu:     true,
        gpu:     true,
        metrics: true,
    };
    pub const fn is_disabled(&self) -> bool
    {
        !self.cpu && !self.gpu && !self.metrics
    }
}