use crate::{
    backend::{BufferRegion, buffer::BufferDescriptor, texture::Texture},
    collections::{DenseArena, Handle},
};
use super::GraphError;

pub enum GraphResource
{
    TransientTexture(wgpu::TextureDescriptor<'static>),
    TransientBuffer(BufferDescriptor),
    ImportedTexture(Texture),
    ImportedBuffer(BufferRegion),
}

impl GraphResource
{
    pub fn is_texture(&self) -> bool
    {
        matches!(
            self,
            Self::TransientTexture(_) |
            Self::ImportedTexture(_)
        )
    }

    pub fn is_buffer(&self) -> bool
    {
        matches!(
            self,
            Self::TransientBuffer(_) |
            Self::ImportedBuffer(_)
        )
    }

    pub fn is_imported(&self) -> bool
    {
        matches!(
            self,
            Self::ImportedTexture(_) |
            Self::ImportedBuffer(_)
        )
    }

    pub fn is_transient(&self) -> bool
    {
        !self.is_imported()
    }

    pub fn texture_format(&self) -> Option<wgpu::TextureFormat>
    {
        match self
        {
            Self::TransientTexture(desc) =>
                    Some(desc.format),

            Self::ImportedTexture(texture) =>
                    Some(texture.as_raw().format()),

            _ => None,
        }
    }

    pub fn texture_usage(&self) -> Option<wgpu::TextureUsages>
    {
        match self
        {
            Self::TransientTexture(desc) =>
                    Some(desc.usage),

            Self::ImportedTexture(texture) =>
                    Some(texture.as_raw().usage()),

            _ => None,
        }
    }

    pub fn buffer_usage(&self) -> Option<wgpu::BufferUsages>
    {
        match self
        {
            Self::TransientBuffer(desc) =>
                    Some(desc.usage),

            Self::ImportedBuffer(region) =>
                    Some(region.raw_region().0.usage()),

            _ => None,
        }
    }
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

pub type ResourceId = Handle<GraphResourceVersion>;

pub struct GraphResources
{
    versions: DenseArena<GraphResourceVersion>,
    physical: std::collections::HashMap<Handle<GraphResource>, CompiledResource>,
}

impl GraphResources
{
    pub fn new(
        versions: DenseArena<GraphResourceVersion>,
        physical: std::collections::HashMap<Handle<GraphResource>, CompiledResource>,
    ) -> Self
    {
        Self
        {
            versions,
            physical
        }
    }
    pub fn resource(&self, id: ResourceId) -> Option<&CompiledResource>
    {
        let version = self.versions.get(id)?;

        self.physical.get(&version.handle)
    }

    pub fn texture(&self, id: ResourceId) -> Result<&Texture, GraphError>
    {
        match self.resource(id)
        {
            Some(CompiledResource::Texture(texture)) => Ok(texture),
            Some(_) => Err(GraphError::ExpectedTexture(id)),
            None => Err(GraphError::MissingResource(id)),
        }
    }

    pub fn buffer(&self, id: ResourceId) -> Result<&BufferRegion, GraphError>
    {
        match self.resource(id)
        {
            Some(CompiledResource::Buffer(buffer)) => Ok(buffer),
            Some(_) => Err(GraphError::ExpectedBuffer(id)),
            None => Err(GraphError::MissingResource(id)),
        }
    }
}
