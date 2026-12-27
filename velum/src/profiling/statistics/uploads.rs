/// Successful instrumented uploads, classified by destination and use.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UploadStatistics
{
    /// Typed buffer writes other than instance uploads.

    pub buffer_writes: u64,
    pub buffer_bytes:  u64,

    pub texture_writes: u64,
    pub texture_bytes:  u64,

    pub instance_allocations: u64,
    pub instance_writes:      u64,
    pub uploaded_instances:   u64,
    pub instance_bytes:       u64,

    /// Bytes declared by external integrations without a destination category.

    pub external_bytes: u64,
}

impl UploadStatistics
{
    pub const fn total_bytes(&self) -> u64
    {
        self
            .buffer_bytes
            .wrapping_add(self.texture_bytes)
            .wrapping_add(self.instance_bytes)
            .wrapping_add(self.external_bytes)
    }
}
