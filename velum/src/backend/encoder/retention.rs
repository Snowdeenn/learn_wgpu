use std::any::Any;

#[derive(Default)]
pub struct FrameRetention
{
    owners: Vec<Box<dyn Any + Send + Sync>>,
}

impl FrameRetention
{
    pub fn new() -> Self
    {
        Self::default()
    }

    pub fn retain<T: Send + Sync + 'static>(&mut self, resource: T)
    {
        self.owners.push(Box::new(resource));
    }

    pub fn clear(&mut self)
    {
        self.owners.clear();
    }

    pub fn len(&self) -> usize
    {
        self.owners.len()
    }

    pub fn is_empty(&self) -> bool
    {
        self.owners.is_empty()
    }
}