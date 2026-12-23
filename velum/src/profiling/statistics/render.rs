/// Encoded render and compute commands, plus successful Glyphon render invocations.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RenderStatistics
{
    pub render_passes:   u64,
    pub compute_passes:  u64,
    pub draw_calls:      u64,
    pub dispatches:      u64,
    pub batches:         u64,
    /// Sum of instance counts from instrumented draw commands.
    pub drawn_instances: u64,
    pub text_draws:      u64,
}
