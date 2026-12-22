// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::ops::Range;

use super::{InitModule, ParticleMask, UpdateModule, sample_uniform};
use crate::collections::Query;
use crate::particle::{ParticleData, type_data::Scale};

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub struct InitScale
{
    pub min: f32,
    pub max: f32,
}

impl InitModule for InitScale
{
    fn write_mask(&self) -> u32
    {
        ParticleMask::SCALE
    }

    fn init(&self, data: &mut ParticleData, range: Range<usize>)
    {
        let values = Query::<&mut Scale>::new().fetch(&mut data.data);

        for value in &mut values[range]
        {
            for component in &mut value.0
            {
                *component = sample_uniform(self.min, self.max);
            }
        }
    }
}

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub struct UpdateScale
{
    pub rate: [f32; 2],
}

impl UpdateModule for UpdateScale
{
    fn read_mask(&self) -> u32
    {
        0
    }

    fn write_mask(&self) -> u32
    {
        ParticleMask::SCALE
    }

    fn update(&self, data: &mut ParticleData, dt: f32)
    {
        let scales = Query::<&mut Scale>::new().fetch(&mut data.data);

        for Scale([x, y]) in scales
        {
            *x += self.rate[0] * dt;
            *y += self.rate[1] * dt;
        }
    }
}
