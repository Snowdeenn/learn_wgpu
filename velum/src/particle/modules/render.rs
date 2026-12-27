// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::{GpuInstance, RenderObject};
use crate::collections::Query;
use crate::particle::{ParticleData, type_data::{Color, Position, Rotation, Scale}};
use super::{ParticleMask, ParticleSample, ParticleRenderInstance, RenderModule, RenderModuleOutput};

/// Extract particle attributes and encode the payload expected by the supplied material.
pub struct RenderGeometry<F>
{
    pub object: RenderObject,
    pub encode: F,
}

impl<T: GpuInstance, F: Fn(ParticleSample) -> T + Send + Sync> RenderModule for RenderGeometry<F>
{
    fn read_mask(&self) -> u32
    {
        ParticleMask::POSITION | ParticleMask::SCALE | ParticleMask::COLOR | ParticleMask::ROTATION
    }

    fn prepare(&self, data: &ParticleData, output: &mut RenderModuleOutput)
    {
        let (positions, scales, colors, rotations) =
            Query::<(&Position, &Scale, &Color, &Rotation)>::new().fetch(&data.data);


        for (((&position, &scale), &color), &rotation) in positions.iter().zip(scales).zip(colors).zip(rotations)
        {
            output.push(ParticleRenderInstance
                {
                    render: (self.encode)(ParticleSample
                        {
                            position: position.0,
                            scale:    scale.0,
                            color:    color.0,
                            rotation: rotation.0,
                            layer:    0,
                        }),
                    object: self.object.clone(),
                });
        }
    }
}
