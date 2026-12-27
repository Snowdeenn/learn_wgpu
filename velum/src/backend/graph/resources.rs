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
