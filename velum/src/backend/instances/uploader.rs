use std::collections::TryReserveError;

use crate::backend::buffer::BufferAllocator;
use crate::backend::{InstanceSource, InstanceStream, RenderError, RenderResult};
use crate::collections::{
    ScratchBuffer,
    memory::{CountQuantity, Element, ElementUnit, Requirement},
};

pub struct InstanceUploader<P, C>
where
    P: bytemuck::Pod + Send + Sync,
    C: CountQuantity<Unit = ElementUnit>,
{
    allocator: BufferAllocator,
    scratch: ScratchBuffer<P, C>,
}

impl<P, C> InstanceUploader<P, C>
where
    P: bytemuck::Pod + Send + Sync,
    C: CountQuantity<Unit = ElementUnit>,
{
    pub fn new(allocator: &BufferAllocator) -> Self {
        Self {
            allocator: allocator.clone(),
            scratch: ScratchBuffer::new(),
        }
    }
    pub fn try_new(allocator: &BufferAllocator) -> Result<Self, TryReserveError> {
        Ok(Self {
            allocator: allocator.clone(),
            scratch: ScratchBuffer::try_new()?,
        })
    }
    pub const fn allocator(&self) -> &BufferAllocator {
        &self.allocator
    }
    pub const fn capacity_bytes(&self) -> usize {
        self.scratch.capacity_bytes()
    }
    pub const fn capacity(&self) -> usize {
        self.scratch.capacity()
    }
}

pub fn upload_from<T, C>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: &[T],
) -> RenderResult<InstanceStream>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
{
    upload_from_with_binding(uploader, instances, T::binding())
}

pub(crate) fn upload_from_with_binding<T, C>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: &[T],
    binding: super::InstanceBinding,
) -> RenderResult<InstanceStream>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
{
    let mut session = uploader
        .scratch
        .begin::<Requirement<Element<C::Magnitude>>>();

    {
        let mut workspace = session.bounded::<C::Magnitude>();

        workspace
            .try_extend(instances.iter().map(InstanceSource::gpu_data))
            .map_err(|e| RenderError::new("instances", e.to_string()))?;
    }

    let finished = session.finish();

    let result = super::gpu::upload(&uploader.allocator, finished.as_slice(), binding);

    finished.reset();

    result
}
