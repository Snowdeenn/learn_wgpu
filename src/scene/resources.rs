use crate::backend;

crate::unique_resource!(Fps, f32);

/// CPU timings and the latest completed GPU measurements for a scene.
#[derive(Default)]
pub struct FrameTimings
{
    pub gpu:                     Option<backend::gpu_profiler::GpuFrameTiming>,
    #[cfg(feature = "profiling-cpu")]
    pub cpu:                     Option<velum::profiling::FrameProfile>,
    #[cfg(feature = "profiling-cpu")]
    pub particle_update:         Option<std::time::Duration>,
    pub surface_acquire:         CpuTiming,
    pub gpu_wait:                CpuTiming,
    pub measure_gpu_wait:        bool,
    pub statistics:              velum::profiling::FrameStatistics,
}

#[derive(Default)]
pub struct CpuTiming
{
    pub last_ms:    f64,
    pub average_ms: f64,
    initialized:    bool,
}

impl CpuTiming
{
    pub fn record(&mut self, duration: std::time::Duration)
    {
        self.last_ms = duration.as_secs_f64() * 1000.0;
        self.average_ms = if self.initialized
        {
            self.average_ms + 0.1 * (self.last_ms - self.average_ms)
        }
        else
        {
            self.last_ms
        };
        self.initialized = true;
    }
}

impl std::fmt::Display for Fps
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        write!(f, "{:.0}", self.0)
    }
}
