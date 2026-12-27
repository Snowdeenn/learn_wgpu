use crate::backend::buffer::AllocError;
use crate::backend::RenderError;
use super::ResourceId;
use std::{error::Error, fmt};

#[derive(Debug)]
pub enum GraphError
{
    MultipleProducer,
    CycleDetected,
    Allocation(AllocError),

    MissingResource(ResourceId),
    ExpectedBuffer(ResourceId),
    ExpectedTexture(ResourceId),

    Construction(RenderError),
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
            Self::MultipleProducer    => formatter.write_str("Multiple producers for the same resource version"),
            Self::CycleDetected       => formatter.write_str("Render graph contains a dependency cycle"),
            Self::Allocation(error)   => write!(formatter, "Graph resource allocation failed: {error}"),
            Self::MissingResource(id) => write!(formatter, "Missing graph resource {id:?}"),
            Self::ExpectedBuffer(id)  => write!(formatter, "Expected a buffer for graph resource {id:?}"),
            Self::ExpectedTexture(id) => write!(formatter, "Expected a texture for graph resource {id:?}"),
            Self::Construction(error) => write!(formatter, "Graph operation construction failed: {error}"),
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
