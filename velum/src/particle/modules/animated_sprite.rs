// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::ops::Range;

use super::over_lifetime::normalized_age;
use super::{ParticleMask, ParticleSample, ParticleRenderInstance, RenderModule, RenderModuleOutput};
use crate::backend::{GpuInstance, RenderObject};
use crate::collections::Query;
use crate::particle::{ParticleData, type_data::{Color, CurrLifetime, Lifetime, Position, Rotation, Scale}};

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
    pub layers: Range<u32>,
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

    fn prepare(&self, data: &ParticleData, output: &mut RenderModuleOutput)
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
        let (positions, scales, colors, ages, lifetimes, rotations) =
            Query::<(&Position, &Scale, &Color, &CurrLifetime, &Lifetime, &Rotation)>::new().fetch(&data.data);
        for i in 0..positions.len()
        {
            let progress = normalized_age(ages[i].0, lifetimes[i].0);
            let frame    = ((progress * frame_count as f32) as u32).min(frame_count - 1);
            let layer    = self.layers.start + frame;
            output.push(ParticleRenderInstance
                {
                    render: (self.encode)(ParticleSample
                        {
                            position: positions[i].0,
                            scale:    scales[i].0,
                            color:    colors[i].0,
                            rotation: rotations[i].0,
                            layer,
                        }),
                    object: self.object.clone(),
                });
        }
    }
}
