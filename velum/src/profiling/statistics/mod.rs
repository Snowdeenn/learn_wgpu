mod render;
mod uploads;
mod frame;

pub use frame::FrameStatistics;
pub use render::RenderStatistics;
pub use uploads::UploadStatistics;

mod graph;
pub use graph::GraphCompilationStats;
