use super::resources::GraphResources;
use super::GraphError;

pub type OperationFactory<O> = Box<
    dyn FnOnce(&GraphResources) -> Result<Box<O>, GraphError>
>;

pub enum GraphOperation<O: ?Sized>
{
    Ready(Box<O>),
    Deferred(OperationFactory<O>),
}

impl<O: ?Sized> GraphOperation<O>
{
    pub fn build(self, resources: &GraphResources) -> Result<Box<O>, GraphError>
    {
        match self
        {
            Self::Ready(operation) => Ok(operation),

            Self::Deferred(factory) => factory(resources),
        }
    }
}
