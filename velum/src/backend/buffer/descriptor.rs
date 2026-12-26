#[derive(Debug, Clone)]
pub struct BufferDescriptor
{
    pub label: Option<String>,
    pub size:  u64,
    pub usage: wgpu::BufferUsages,
}
