
use super::{RenderStatistics, UploadStatistics};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FrameStatistics
{
    pub render:  RenderStatistics,
    pub uploads: UploadStatistics,
}
