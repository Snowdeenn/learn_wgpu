// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::ops::Range;

use crate::particle::ParticleData;
use crate::particle::modules::UpdateModule;
use crate::particle::type_data::{Accel, Position, Velocity};

use super::{InitModule, ParticleMask};
use crate::collections::Query;

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub struct InitPos
{
    pub min: f32,
    pub max: f32,
}

impl InitModule for InitPos
{
    fn write_mask(&self) -> u32
    {
        ParticleMask::POSITION
    }

    fn init(&self, data: &mut ParticleData, range: Range<usize>)
    {
        let pos = Query::<&mut Position>::new().fetch(&mut data.data);

        for ps in &mut pos[range]
        {
            let x = super::sample_uniform(self.min, self.max);
            let y = super::sample_uniform(self.min, self.max);

            ps.0[0] = x;
            ps.0[1] = y;
        }
    }
}

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub struct UpdatePos;

impl UpdateModule for UpdatePos
{
    fn read_mask(&self) -> u32
    {
        ParticleMask::VELOCITY | ParticleMask::ACCEL
    }

    fn write_mask(&self) -> u32
    {
        ParticleMask::POSITION
    }

    fn update(&self, data: &mut ParticleData, dt: f32)
    {
        let (pos, velo, accel) =
            Query::<(&mut Position, &Velocity, &Accel)>::new().fetch(&mut data.data);
        for (i, pos) in pos.iter_mut().enumerate()
        {
            pos.0[0] += velo[i].0[0] * accel[i].0 * dt;
            pos.0[1] += velo[i].0[1] * accel[i].0 * dt;
        }
    }
}
