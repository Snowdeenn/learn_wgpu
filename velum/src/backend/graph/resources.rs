use crate::{
    backend::{BufferRegion, buffer::BufferDescriptor, texture::Texture},
    collections::Handle,
};

pub struct GraphResource
{
    pub origin: GraphResourceOrigin,
    pub kind:   GraphResourceKind,
}

pub enum GraphResourceKind
{
    Texture(wgpu::TextureDescriptor<'static>),
    Buffer(BufferDescriptor),
}

pub enum GraphResourceOrigin
{
    Transient,
    Imported(ImportedResource),
}

pub enum ImportedResource
{
    Texture(Texture),
    Buffer(BufferRegion),
}

pub struct GraphResourceVersion
{
    pub handle:  Handle<GraphResource>,
    pub version: u64,
}

pub struct GraphResourceLifeTime
{
    pub first: usize,
    pub last:  usize,
}

pub enum CompiledResource
{
    Texture(Texture),
    Buffer(BufferRegion),
}
