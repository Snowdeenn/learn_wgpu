// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::DrawSortKey;
use crate::backend::instances::{Instance, ResolvedInstanceSource};
use crate::backend::{
    instances::{self, InstanceData},
    texture::{AtlasRegionHandle, TextureAsset},
    RenderObject, RenderResult, RenderPhase,
};
use super::resolve::ResolvedSprite;
use super::Batch;
use crate::collections::memory::{ElementUnit, CountQuantity};


#[derive(Debug, Clone)]
pub enum Sprite
{
    Separate
    {
        texture: TextureAsset,
        indices: std::ops::Range<u32>,
    },
    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    Array
    {
        texture: TextureAsset,
        layer:   u32,
        indices: std::ops::Range<u32>,
    },
    Atlas
    {
        texture: TextureAsset,
        region:  AtlasRegionHandle,
        indices: std::ops::Range<u32>,
    },
    Animated
    {
        texture:       TextureAsset,
        layers:        std::ops::Range<u32>,
        current_layer: u32,
        elapsed:       f32,
        indices:       std::ops::Range<u32>,
    },
}

pub trait SpriteInstance: ResolvedInstanceSource<ResolvedSprite>
{
    fn sort_key(&self) -> DrawSortKey
    {
        DrawSortKey::default()
    }
    fn sprite(&self) -> &Sprite;
    fn sprite_mut(&mut self) -> &mut Sprite;
}

pub fn submit_sprites<T, C>(
    uploader: &mut instances::InstanceUploader<T::Gpu, C>,
    instances: &[T],
    phase: &mut RenderPhase,
    describe: impl FnMut(&T) -> RenderResult<RenderObject>,
) -> RenderResult<()>
where
    T: SpriteInstance,
    C: CountQuantity<Unit = ElementUnit>,
{
    let prepared = super::prepare::prepare_sprites(
        uploader,
        instances,
        describe,
    )?;

    instances::submit_prepared(prepared, phase);

    Ok(())
}
pub fn submit_sprite_batch<T, C>(
    uploader: &mut instances::InstanceUploader<T::Gpu, C>,
    instances: &[T],
    batch: &Batch,
    object: RenderObject,
    phase: &mut RenderPhase,
) -> RenderResult<()>
where
    T: SpriteInstance,
    C: CountQuantity<Unit = ElementUnit>,
{
    let prepared = super::prepare::prepare_sprite_batch(
        uploader,
        instances,
        batch,
        object,
    )?;

    instances::submit_prepared(prepared, phase);

    Ok(())
}
pub fn submit_sprite_batches<T, C>(
    uploader: &mut instances::InstanceUploader<T::Gpu, C>,
    instances: &[T],
    batches: &[Batch],
    phase: &mut RenderPhase,
    describe: impl FnMut(&Batch) -> RenderResult<RenderObject>,
) -> RenderResult<()>
where
    T: SpriteInstance,
    C: CountQuantity<Unit = ElementUnit>,
{
    let prepared = super::prepare::prepare_sprite_batches(
        uploader,
        instances,
        batches,
        describe,
    )?;

    instances::submit_prepared(prepared, phase);

    Ok(())
}


pub fn run_animated<T: SpriteInstance + Instance>(instances: &mut InstanceData<T>, dt: f32)
{
    for inst in &mut **instances
    {
        if let Sprite::Animated {
            layers,
            current_layer,
            elapsed,
            ..
        } = inst.sprite_mut()
        {
            let frame_count = layers.end.saturating_sub(layers.start);
            if frame_count > 0
            {
                let animation_fps = frame_count as f32;
                let duration      = frame_count as f32 / animation_fps;

                *elapsed = (*elapsed + dt) % duration;
                let frame = (*elapsed * animation_fps) as u32;
                *current_layer = layers.start + frame.min(frame_count - 1);
            }
        }
    }
}
