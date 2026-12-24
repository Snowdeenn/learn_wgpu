// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::InstanceUploader;
use crate::backend::{
    BufferRegion, RenderError, RenderObject, RenderPhase, RenderResult, VertexLayout,
};
use crate::backend::{buffer, instances::Instance};
use crate::collections::memory::{CountQuantity, ElementUnit};
use crate::profile_scope;

/// GPU-transferable application data. `Pod` makes padding and byte-copy rules explicit.
/// The associated binding is checked against the material's schema/layout at draw time.
pub trait GpuInstance: Instance + bytemuck::Pod + Send + Sync
{
    fn binding() -> InstanceBinding;
}

/// CPU application object with an associated GPU representation, without a fixed
/// fixed format conversion. Metadata and IDs can stay outside its Pod payload.
pub trait InstanceSource
{
    type Gpu: bytemuck::Pod + Send + Sync;
    fn gpu_data(&self) -> Self::Gpu;
    fn binding() -> InstanceBinding;
}

impl<T> InstanceSource for &T
where
    T: InstanceSource + ?Sized,
{
    type Gpu = T::Gpu;

    fn gpu_data(&self) -> Self::Gpu
    {
        T::gpu_data(*self)
    }

    fn binding() -> InstanceBinding
    {
        T::binding()
    }
}

pub trait ObjectInstance: InstanceSource
{
    fn geometry(&self) -> std::sync::Arc<crate::backend::Geometry>;
    fn material(&self) -> crate::backend::Material;
    fn sort_key(&self) -> crate::backend::DrawSortKey
    {
        Default::default()
    }
}
/// Submit owned geometry/material descriptions through the common object path.
pub fn submit<T, C>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: &[T],
    phase: &mut RenderPhase,
) -> RenderResult<()>
where
    T: ObjectInstance,
    C: CountQuantity<Unit = ElementUnit>,
{
    submit_with(uploader, instances, phase, |instance|
        {
            let mut object = RenderObject::new(instance.geometry(), instance.material());

            object.sort_key = instance.sort_key();

            Ok(object)
        })
}

/// Application metadata stays on the CPU; each description supplies geometry,
/// material, extra bindings and sorting. Uploads use the uploader's allocator;
/// every material must belong to the same device as that allocator.
/// No objects are added to the phase if description or upload fails.
pub fn submit_with<T, C>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: &[T],
    phase: &mut RenderPhase,
    describe: impl FnMut(&T) -> RenderResult<RenderObject>,
) -> RenderResult<()>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
{
    let prepared = prepare_with(uploader, instances, describe)?;

    submit_prepared(prepared, phase);

    Ok(())
}

pub struct PreparedInstances
{
    pub(crate) objects: Vec<RenderObject>,
}

pub fn try_prepare_with_iter<T, C, I>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: I,
    mut describe: impl FnMut(&T) -> RenderResult<RenderObject>,
) -> RenderResult<PreparedInstances>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
    I: IntoIterator<Item = RenderResult<T>>,
{
    let chunk_size = chunk_capacity::<T, C>(uploader)?;

    let mut objects   = Vec::new();
    let mut instances = instances.into_iter().peekable();

    while instances.peek().is_some()
    {
        let start = objects.len();

        let context = uploader.allocator().context().clone();

        let chunk = instances
            .by_ref()
            .take(chunk_size)
            .map(|instance|
            {
                let instance = instance?;
                let object   = describe(&instance)?;

                if !context.same_device(object.material.context())
                {
                    return Err(RenderError::new(
                            "instances",
                            "instance stream and material belong to different devices",
                        ));
                }

                objects.push(object);
                Ok(instance)
            });

        let stream = super::uploader::try_upload_iter(uploader, chunk)?;
        crate::velum_operation!(chunks);

        for (index, object) in objects[start..]
            .iter_mut()
            .enumerate()
        {
            let index = index as u32;

            object.instance_stream = Some(stream.clone());
            object.instances       = index..index + 1;
        }
    }

    Ok(PreparedInstances
        {
            objects
        })
}
pub fn prepare_with_iter<T, C, I>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: I,
    describe: impl FnMut(&T) -> RenderResult<RenderObject>,
) -> RenderResult<PreparedInstances>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
    I: IntoIterator<Item = T>,
{
    try_prepare_with_iter(uploader, instances.into_iter().map(Ok), describe)
}
pub fn prepare_with<T, C>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: &[T],
    mut describe: impl FnMut(&T) -> RenderResult<RenderObject>,
) -> RenderResult<PreparedInstances>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
{
    prepare_with_iter(uploader, instances.iter(), |instance| describe(*instance))
}
pub fn try_prepare_batch_iter<T, C, I>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: I,
    object: RenderObject,
) -> RenderResult<PreparedInstances>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
    I: IntoIterator<Item = RenderResult<T>>,
{
    let chunk_size = chunk_capacity::<T, C>(uploader)?;
    if !uploader
        .allocator()
        .context()
        .same_device(object.material.context())
    {
        return Err(RenderError::new(
                "instances",
                "instance stream and material belong to different devices",
            ));
    }
    let mut objects = Vec::new();

    let mut instances = instances.into_iter().peekable();

    while instances.peek().is_some()
    {
        let chunk = instances.by_ref().take(chunk_size);

        let stream = super::uploader::try_upload_iter(uploader, chunk)?;
        crate::velum_operation!(chunks);
        let count  = stream.count();

        objects.push(
            object.clone().with_instances(stream, 0..count)
        );
    }
    Ok(PreparedInstances
        {
            objects
        })
}
pub fn prepare_batch_iter<T, C, I>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: I,
    object: RenderObject,
) -> RenderResult<PreparedInstances>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
    I: IntoIterator<Item = T>,
{
    try_prepare_batch_iter(uploader, instances.into_iter().map(Ok), object)
}

/// Prepare one object per chunk using a shared geometry, material and sort key.
/// The object's previous instance stream and range are replaced. Its material
/// must use the uploader's device. Each stream uses `T::binding()`.
pub fn prepare_batch<T, C>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: &[T],
    object: RenderObject,
) -> RenderResult<PreparedInstances>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
{
    prepare_batch_iter(uploader, instances.iter(), object)
}

/// Prepare and submit one object per chunk. An error leaves the phase unchanged.
pub fn submit_batch<T, C>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: &[T],
    object: RenderObject,
    phase: &mut RenderPhase,
) -> RenderResult<()>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
{
    let prepared = prepare_batch(uploader, instances, object)?;
    submit_prepared(prepared, phase);
    Ok(())
}

fn chunk_capacity<T, C>(uploader: &InstanceUploader<T::Gpu, C>) -> RenderResult<usize>
where
    T: InstanceSource,
    C: CountQuantity<Unit = ElementUnit>,
{
    let stride = std::mem::size_of::<T::Gpu>();
    if stride == 0
        || stride > buffer::BufferArena::PAGE_SIZE as usize
    {
        return Err(RenderError::new("instances", "invalid GPU stride"));
    }
    let chunk_size = (buffer::BufferArena::PAGE_SIZE as usize / stride).min(uploader.capacity());

    if chunk_size == 0
    {
        return Err(RenderError::new("instances", "zero uploader capacity"));
    }

    Ok(chunk_size)
}

pub fn submit_prepared(prepared: PreparedInstances, phase: &mut RenderPhase)
{
    for mut object in prepared.objects
    {
        object.phase = phase.id;
        phase.push(object);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstanceBinding
{
    Storage
    {
        group:   u32,
        binding: u32
    },
    Vertex
    {
        slot:   u32,
        layout: VertexLayout
    },
}

pub fn upload<T: bytemuck::Pod + Send + Sync>(
    allocator: &buffer::BufferAllocator,
    values: &[T],
    binding: InstanceBinding,
) -> RenderResult<InstanceStream>
{
    #[cfg(feature="profiling-metrics")]
    let _metrics =crate::profiling::mask_foreign(allocator.context());
    let _scope   = profile_scope!("instances.upload");
    let count = u32::try_from(values.len())
        .map_err(|_| RenderError::new("instances", "too many instances"))?;

    let stride = std::mem::size_of::<T>() as u64;

    validate_layout(count, stride, &binding)?;

    let owner = buffer::allocate_in::<T, buffer::StorageVertex>(&allocator, count as u64)
        .map_err(|e| RenderError::new("instances", e.to_string()))?;

    let stream = InstanceStream::from_region(BufferRegion::from_buffer(&owner)?, count, stride, binding)?;
    let bytes = buffer::write_bytes(&owner, 0, bytemuck::cast_slice(values))
        .map_err(|e| RenderError::new("instances", e.to_string()))?;

    crate::backend::report::record_allocation();
    crate::backend::report::record_instance_upload(u64::from(count), bytes);

    Ok(stream)
}
fn validate_layout(count: u32, stride: u64, binding: &InstanceBinding) -> RenderResult<u64>
{
    if count      == 0
        || stride == 0
    {
        return Err(RenderError::new("instances", "empty or zero-sized stream"));
    }

    if let InstanceBinding::Vertex { layout, .. } = binding
    {
        if layout.stride        != stride
            || layout.step_mode != wgpu::VertexStepMode::Instance
        {
            return Err(RenderError::new(
                    "instances",
                    "invalid instance vertex layout",
                ));
        }
    }

    u64::from(count)
        .checked_mul(stride)
        .ok_or_else(|| RenderError::new("instances", "stream size overflow"))
}
fn validate_region(region: &BufferRegion, required_size: u64, binding: &InstanceBinding,) -> RenderResult<()>
{
    if region.len() < required_size
    {
        return Err(RenderError::new(
                "instance",
                &format!(
                "Region size invalid: got {}, wanted {required_size}",
                region.len()
            ),
            ));
    }

    let alignment = match binding
    {
        InstanceBinding::Storage { .. } =>
        {
            region
                .context()
                .device()
                .limits()
                .min_storage_buffer_offset_alignment as u64
        }
        InstanceBinding::Vertex { .. } => wgpu::VERTEX_ALIGNMENT,
    };
    if !region.is_aligned(alignment)
    {
        return Err(RenderError::new("instances", "misaligned buffer region"));
    }

    Ok(())
}

#[derive(Clone)]
pub struct InstanceStream
{
    pub(crate) region:  BufferRegion,
    pub(crate) count:   u32,
    pub(crate) stride:  u64,
    pub(crate) binding: InstanceBinding,
}

impl InstanceStream
{
    pub fn from_region(region: BufferRegion, count: u32, stride: u64, binding: InstanceBinding,) -> RenderResult<Self>
    {
        let required_size = validate_layout(count, stride, &binding)?;
        validate_region(&region, required_size, &binding)?;

        Ok(Self
            {
                region,
                count,
                stride,
                binding,
            })
    }
    /// Allows the application's layout to place instances at different locations.

    pub fn count(&self) -> u32
    {
        self.count
    }
    pub fn binding(&self) -> &InstanceBinding
    {
        &self.binding
    }
    pub fn region(&self) -> &BufferRegion
    {
        &self.region
    }
}
