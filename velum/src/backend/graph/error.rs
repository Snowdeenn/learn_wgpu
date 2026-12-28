use crate::backend::graph::{GraphResource, RenderNode};
use crate::{backend::buffer::AllocError, collections::Handle};
use crate::backend::RenderError;
use super::ResourceId;
use std::{error::Error, fmt};

#[derive(Debug)]
pub enum GraphError
{
    Conflict(Handle<RenderNode>, ResourceId),
    MultipleProducer,
    CycleDetected,
    Allocation(AllocError),

    MissingResource(ResourceId),
    ExpectedBuffer(ResourceId),
    ExpectedTexture(ResourceId),

    Construction(RenderError),

    DeviceMismatch(Handle<GraphResource>),
    InvalidTargets(Handle<RenderNode>),
    InvalidExtent(Handle<GraphResource>),
    InvalidResource(Handle<GraphResource>),
    InvalidVersion(ResourceId),
    InvalidOutput(ResourceId),
    UninitializedResource(ResourceId),
    ReadWriteSameVersion
    {
        node:     Handle<RenderNode>,
        resource: ResourceId
    },
    InvalidResourceReference
    {
        version:  ResourceId,
        resource: Handle<GraphResource>
    },
    DuplicateVersion
    {
        resource: Handle<GraphResource>,
        version:  u64
    },
    InvalidNodeResource
    {
        node:     Handle<RenderNode>,
        resource: ResourceId
    },
    UndeclaredAttachment
    {
        node:     Handle<RenderNode>,
        resource: ResourceId
    },
    InvalidAttachment
    {
        node:     Handle<RenderNode>,
        resource: ResourceId,
        depth:    bool
    },
}

impl From<RenderError> for GraphError
{
    fn from(error: RenderError) -> Self
    {
        Self::Construction(error)
    }
}

impl From<AllocError> for GraphError
{
    fn from(error: AllocError) -> Self
    {
        Self::Allocation(error)
    }
}

impl fmt::Display for GraphError
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        match self
        {
            Self::Conflict(node,id)   => write!(formatter,"Conflicting access to {id:?} in {node:?}"),
            Self::MultipleProducer    => formatter.write_str("Multiple producers for the same resource version"),
            Self::CycleDetected       => formatter.write_str("Render graph contains a dependency cycle"),
            Self::Allocation(error)   => write!(formatter, "Graph resource allocation failed: {error}"),
            Self::MissingResource(id) => write!(formatter, "Missing graph resource {id:?}"),
            Self::ExpectedBuffer(id)  => write!(formatter, "Expected a buffer for graph resource {id:?}"),
            Self::ExpectedTexture(id) => write!(formatter, "Expected a texture for graph resource {id:?}"),
            Self::Construction(error) => write!(formatter, "Graph operation construction failed: {error}"),
            Self::DeviceMismatch(id)  => write!(formatter, "Resources: {id:?} context is different from the graph one"),
            Self::InvalidTargets(id)  => write!(formatter,"Incompatible attachments for {id:?}"),
            Self::InvalidExtent(id)   => write!(formatter,"Invalid texture extent or mip count for {id:?}"),
            Self::InvalidResource(id) => write!(formatter, "Invalid graph resource or descriptor {id:?}"),
            Self::InvalidVersion(id)  => write!(formatter, "Unknown graph resource version {id:?}"),
            Self::InvalidOutput(id)   => write!(formatter, "Graph output references unknown resource version {id:?}"),
            Self::UninitializedResource(id) =>
                write!(formatter, "Graph uses uninitialized resource version {id:?}"),
            Self::ReadWriteSameVersion { node, resource } =>
                write!(formatter, "Node {node:?} reads and writes resource version {resource:?}"),
            Self::InvalidResourceReference { version, resource } =>
                write!(formatter, "Version {version:?} references unknown resource {resource:?}"),
            Self::DuplicateVersion { resource, version } =>
                write!(formatter, "Duplicate version {version} for resource {resource:?}"),
            Self::InvalidNodeResource { node, resource } =>
                write!(formatter, "Node {node:?} references unknown resource version {resource:?}"),
            Self::UndeclaredAttachment { node, resource } =>
                write!(formatter, "Node {node:?} does not declare attachment {resource:?} in write"),
            Self::InvalidAttachment { node, resource, depth } =>
            {
                let role = if *depth
                {
                    "depth"
                }
                else
                {
                    "color"
                };
                write!(formatter, "Node {node:?} cannot use {resource:?} as a {role} attachment")
            }
        }
    }
}

impl Error for GraphError
{
    fn source(&self) -> Option<&(dyn Error + 'static)>
    {
        match self
        {
            Self::Allocation(error)   => Some(error),
            Self::Construction(error) => Some(error),
            _                         => None,
        }
    }
}
