use crate::backend::{RenderError, RenderResult, RenderObject};
use crate::backend::instances::{self, InstanceUploader, PreparedInstances};
use crate::collections::memory::{CountQuantity, ElementUnit};
use super::SpriteInstance;
use super::Batch;

pub fn prepare_sprites<T, C>(
    uploader: &mut instances::InstanceUploader<T::Gpu, C>,
    instances: &[T],
    mut describe: impl FnMut(&T) -> RenderResult<RenderObject>,
) -> RenderResult<instances::PreparedInstances>
where
    T: SpriteInstance,
    C: CountQuantity<Unit = ElementUnit>,
{
    let sources = instances
        .iter()
        .map(|instance|
        {
            instances::resolve(instance, |source|
                {
                    super::resolve::resolve_sprite(source.sprite())
                })
        });

    instances::try_prepare_with_iter(
        uploader,
        sources,
        |resolved|
        {
            let source = *resolved.source();

            let mut object = describe(source)?;
            object.sort_key = source.sort_key();

            Ok(object)
        },
    )
}
pub fn prepare_sprite_batch<T, C>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: &[T],
    batch: &Batch,
    mut object: RenderObject,
) -> RenderResult<PreparedInstances>
where
    T: SpriteInstance,
    C: CountQuantity<Unit = ElementUnit>,
{
    let slice = instances
        .get(
        batch.range.start as usize
                ..batch.range.end as usize
    )
        .ok_or_else(||
        {
            RenderError::new("sprites", "invalid batch range")
        })?;

    if object.geometry.elements != batch.indices
    {
        let geometry = std::sync::Arc::make_mut(&mut object.geometry);
        geometry.elements = batch.indices.clone();
    }

    object
        .geometry
        .validate_for(
        uploader.allocator().context()
    )?;

    let sources = slice
        .iter()
        .map(|instance|
        {
            let (resource, start, end) = super::sort_key(instance);

            if &resource        != &batch.resource
                || (start..end) != batch.indices
            {
                return Err(RenderError::new(
                        "sprites",
                        "incompatible sprite batch",
                    ));
            }

            instances::resolve(instance, |source|
                {
                    super::resolve_sprite(source.sprite())
                })
        });

    instances::try_prepare_batch_iter(
        uploader,
        sources,
        object,
    )
}
pub fn prepare_sprite_batches<T, C>(
    uploader: &mut InstanceUploader<T::Gpu, C>,
    instances: &[T],
    batches: &[Batch],
    mut describe: impl FnMut(&Batch) -> RenderResult<RenderObject>,
) -> RenderResult<PreparedInstances>
where
    T: SpriteInstance,
    C: CountQuantity<Unit = ElementUnit>,
{
    let mut prepared = PreparedInstances
    {
        objects: Vec::new(),
    };

    for batch in batches
    {
        let object = describe(batch)?;

        let mut batch_instances = prepare_sprite_batch(
            uploader,
            instances,
            batch,
            object,
        )?;

        prepared.objects.append(&mut batch_instances.objects);
    }

    Ok(prepared)
}