use super::gpu::{GpuProfilingConfig, GpuProfilingLevel};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfilingConfig
{
    pub cpu:     bool,
    pub gpu:     GpuProfilingConfig,
    pub metrics: bool,
}

impl ProfilingConfig
{
    pub const DISABLED: Self = Self
    {
        cpu:     false,
        gpu:     GpuProfilingConfig::DISABLED,
        metrics: false,
    };

    pub const FULL: Self = Self
    {
        cpu: true,
        gpu: GpuProfilingConfig
        {
            level: GpuProfilingLevel::Detailed,
            ..GpuProfilingConfig::DISABLED
        },
        metrics: true,
    };
    pub const fn is_disabled(&self) -> bool
    {
        !self.cpu && matches!(self.gpu.level, GpuProfilingLevel::Disabled) && !self.metrics
    }
}
