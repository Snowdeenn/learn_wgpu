// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::ops::Range;

use super::over_lifetime::normalized_age;
use super::{ParticleMask, ParticleSample, ParticleRenderInstance, RenderModule, RenderModuleOutput};
use crate::backend::{GpuInstance, RenderObject};
use crate::particle::data::{Access, ParticleView};

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
/// Animates the layer attribute over particle lifetime.
/// The supplied material must sample a texture array containing `layers`.
pub struct RenderAnimatedSprite<F>
{
    pub object: RenderObject,
    pub encode: F,
    pub layers:  Range<u32>,
}

impl<T: GpuInstance, F: Fn(ParticleSample) -> T + Send + Sync> RenderModule for RenderAnimatedSprite<F>
{
    fn read_mask(&self) -> u32
    {
        ParticleMask::POSITION
        | ParticleMask::SCALE
        | ParticleMask::COLOR
        | ParticleMask::CURR_LIFETIME
        | ParticleMask::LIFETIME
        | ParticleMask::ROTATION
    }

    fn prepare(&self, view: ParticleView<'_>, output: &mut RenderModuleOutput)
    {
        let Some(frame_count) = self
            .layers
            .end
            .checked_sub(self.layers.start)
            .filter(|&count| count > 0)
        else
        {
            return;
        };
        let (
            Some(Access::Read(positions)),
            Some(Access::Read(scales)),
            Some(Access::Read(colors)),
            Some(Access::Read(ages)),
            Some(Access::Read(lifetimes)),
            Some(Access::Read(rotations)),
        ) = (
            view.pos,
            view.scale,
            view.color,
            view.curr_lifetime,
            view.lifetime,
            view.rotation,
        )
        else
        {
            unreachable!("animated sprite attributes are required");
        };
        for i in 0..positions.len()
        {
            let progress = normalized_age(ages[i], lifetimes[i]);
            let frame    = ((progress * frame_count as f32) as u32).min(frame_count - 1);
            let layer    = self.layers.start + frame;
            output.push(ParticleRenderInstance
                {
                    render: (self.encode)(ParticleSample {
                        position: positions[i], scale: scales[i], color: colors[i],
                        rotation: rotations[i], layer,
                    }),
                    object: self.object.clone(),
                });
        }
    }
}
