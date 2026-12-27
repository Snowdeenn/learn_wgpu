// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{ParticleMask, ParticleSample, ParticleRenderInstance, RenderModule, RenderModuleOutput};
use crate::backend::{GpuInstance, RenderObject};
use crate::collections::Query;
use crate::particle::{ParticleData, type_data::{Color, Trail}};

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
/// Extracts one geometry instance per trail segment.
/// The object geometry should be centered and have unit length along its X axis.
pub struct RenderTrail<F>
{
    pub object:     RenderObject,
    pub encode:     F,
    pub max_points: usize,
    pub width:      f32,
}

impl<T: GpuInstance, F: Fn(ParticleSample) -> T + Send + Sync> RenderModule for RenderTrail<F>
{
    fn trail_capacity(&self) -> usize
    {
        self.max_points
    }

    fn read_mask(&self) -> u32
    {
        ParticleMask::TRAIL | ParticleMask::COLOR
    }

    fn prepare(&self, data: &ParticleData, output: &mut RenderModuleOutput)
    {
        assert!(self.width.is_finite() && self.width >= 0.0);
        if self.max_points < 2
            || self.width == 0.0
        {
            return;
        }
        let (histories, colors) = Query::<(&Trail, &Color)>::new().fetch(&data.data);
        for (history, &color) in histories.iter().zip(colors)
        {
            let start = history.0.len().saturating_sub(self.max_points);
            for (a, b) in history
                .0
                .iter()
                .skip(start)
                .zip(history.0.iter().skip(start + 1))
            {
                let delta  = [b[0] - a[0], b[1] - a[1]];
                let length = delta[0].hypot(delta[1]);
                if length == 0.0
                {
                    continue;
                }
                output.push(ParticleRenderInstance
                    {
                        render: (self.encode)(ParticleSample
                            {
                                position: [a[0] + delta[0] * 0.5, a[1] + delta[1] * 0.5],
                                scale:    [length, self.width],
                                color:    color.0,
                                rotation: delta[1].atan2(delta[0]),
                                layer:    0,
                            }),
                        object: self.object.clone(),
                    });
            }
        }
    }
}
