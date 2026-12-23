use std::collections::TryReserveError;

use crate::backend::buffer::BufferAllocator;
use crate::backend::{InstanceSource, InstanceStream, RenderError, RenderResult};
use crate::collections::{
    ScratchBuffer,
    memory::{CountQuantity, Element, ElementUnit, Requirement},
};
use crate::profile_scope;

pub struct InstanceUploader<P, C>
where
    P: bytemuck::Pod + Send + Sync,
    C: CountQuantity<Unit = ElementUnit>,
{
    allocator: BufferAllocator,
    scratch:   ScratchBuffer<P, C>,
}

impl<P, C> InstanceUploader<P, C>
where
    P: bytemuck::Pod + Send + Sync,
    C: CountQuantity<Unit = ElementUnit>,
{
    pub fn new(allocator: &BufferAllocator) -> Self
    {
        Self
        {
            allocator: allocator.clone(),
            scratch:   ScratchBuffer::new(),
        }
    }
    pub fn try_new(allocator: &BufferAllocator) -> Result<Self, TryReserveError>
    {
        Ok(Self
            {
                allocator: allocator.clone(),
                scratch:   ScratchBuffer::try_new()?,
            })
    }
    pub const fn allocator(&self) -> &BufferAllocator
    {
        &self.allocator
    }
    pub const fn capacity_bytes(&self) -> usize
    {
        self.scratch.capacity_bytes()
    }
    pub const fn capacity(&self) -> usize
    {
        self.scratch.capacity()
    }
}

pub fn upload_from<T, C>(uploader: &mut InstanceUploader<T::Gpu, C>, instances: &[T],) -> RenderResult<InstanceStream>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
{
    upload_iter(uploader, instances.iter())
}

pub fn upload_iter<T, C, I>(uploader: &mut InstanceUploader<T::Gpu, C>, instances: I,) -> RenderResult<InstanceStream>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
    I: IntoIterator<Item = T>,
{
    try_upload_iter(uploader, instances.into_iter().map(Ok))
}

pub fn try_upload_iter<T, C, I>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: I,
) -> RenderResult<InstanceStream>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
    I: IntoIterator<Item = RenderResult<T>>,
{
    let mut session =
        uploader.scratch.begin::<Requirement<Element<C::Magnitude>>>();
    {
        let mut workspace =
            session.bounded::<C::Magnitude>();
        {
            let _scope = profile_scope!("instances.pack");
            for instance in instances
            {
                let instance = instance?;

                workspace
                    .try_push(instance.gpu_data())
                    .map_err(|error|
                    {
                        RenderError::new(
                            "instances",
                            error.to_string(),
                        )
                    }
                )?;
            }
        }
    }

    let finished = session.finish();

    let result = super::upload(
        &uploader.allocator,
        finished.as_slice(),
        T::binding(),
    );

    finished.reset();

    result
}
