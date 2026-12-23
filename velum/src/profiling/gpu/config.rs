use wgpu::Features as F;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum GpuProfilingLevel
{
    #[default]
    Disabled,
    Passes,
    Encoders,
    Detailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuProfilingConfig
{
    pub level:                   GpuProfilingLevel,
    pub queries_per_block:       u32,
    pub max_pending_submissions: usize,
    pub max_query_blocks:        usize,
}
impl GpuProfilingConfig
{
    pub const DISABLED: Self = Self
    {
        level:                   GpuProfilingLevel::Disabled,
        queries_per_block:       128,
        max_pending_submissions: 8,
        max_query_blocks:        32,
    };
}
impl Default for GpuProfilingConfig
{
    fn default() -> Self
    {
        Self::DISABLED
    }
}

pub fn valid_config(c: GpuProfilingConfig) -> bool
{
    (2..=wgpu::QUERY_SET_MAX_QUERIES).contains(&c.queries_per_block)
    && c.queries_per_block.is_multiple_of(2)
    && (1..=1024).contains(&c.max_pending_submissions)
    && (1..=1024).contains(&c.max_query_blocks)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuProfilingCapabilities
{
    pub timestamp_queries:          bool,
    pub timestamps_inside_encoders: bool,
    pub timestamps_inside_passes:   bool,
}
pub fn capabilities(f: F) -> GpuProfilingCapabilities
{
    GpuProfilingCapabilities
    {
        timestamp_queries:          f.contains(F::TIMESTAMP_QUERY),
        timestamps_inside_encoders: f.contains(F::TIMESTAMP_QUERY_INSIDE_ENCODERS),
        timestamps_inside_passes:   f.contains(F::TIMESTAMP_QUERY_INSIDE_PASSES),
    }
}
pub fn effective_level(request: GpuProfilingLevel, c: GpuProfilingCapabilities) -> GpuProfilingLevel
{
    use GpuProfilingLevel::*;
    request.min(if !cfg!(feature = "profiling-gpu")
        || !c.timestamp_queries
        {
            Disabled
        }
        else if !c.timestamps_inside_encoders
        {
            Passes
        }
        else if !c.timestamps_inside_passes
        {
            Encoders
        }
        else
        {
            Detailed
        })
}
pub fn device_features(required: F, supported: F, request: GpuProfilingLevel) -> F
{
    use GpuProfilingLevel::*;
    let level = effective_level(request, capabilities(supported));
    let mut f = required;
    if level >= Passes
    {
        f |= F::TIMESTAMP_QUERY;
    }
    if level >= Encoders
    {
        f |= F::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    }
    if level >= Detailed
    {
        f |= F::TIMESTAMP_QUERY_INSIDE_PASSES;
    }
    f
}

#[cfg(feature = "profiling-gpu")]
pub fn effective_config(
    c: &crate::backend::context::Context,
) -> Result<GpuProfilingConfig, crate::profiling::ProfilingConfigError>
{
    let mut config = crate::profiling::configuration(c)?.map(|p| p.gpu).unwrap_or_default();
    config.level = effective_level(config.level, super::device_capabilities(c));
    Ok(config)
}
