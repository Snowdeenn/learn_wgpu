// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::ops::Range;

use super::{InitModule, ParticleMask, UpdateModule, sample_uniform};
use crate::collections::Query;
use crate::particle::{ParticleData, type_data::{CurrLifetime, Lifetime}};

pub struct RandomLifetime
{
    pub min: f32,
    pub max: f32,
}

impl InitModule for RandomLifetime
{
    fn write_mask(&self) -> u32
    {
        ParticleMask::LIFETIME
    }

    fn init(&self, data: &mut ParticleData, range: Range<usize>)
    {
        let lifetimes = Query::<&mut Lifetime>::new().fetch(&mut data.data);

        for lifetime in &mut lifetimes[range]
        {
            lifetime.0 = sample_uniform(self.min, self.max);
        }
    }
}

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub struct InitAge;

impl InitModule for InitAge
{
    fn write_mask(&self) -> u32
    {
        ParticleMask::CURR_LIFETIME
    }

    fn init(&self, data: &mut ParticleData, range: Range<usize>)
    {
        let ages = Query::<&mut CurrLifetime>::new().fetch(&mut data.data);

        ages[range].fill(CurrLifetime(0.0));
    }
}

pub struct UpdateAge;

impl UpdateModule for UpdateAge
{
    fn read_mask(&self) -> u32
    {
        0
    }

    fn write_mask(&self) -> u32
    {
        ParticleMask::CURR_LIFETIME
    }

    fn update(&self, data: &mut ParticleData, dt: f32)
    {
        let ages = Query::<&mut CurrLifetime>::new().fetch(&mut data.data);

        for age in ages
        {
            age.0 += dt;
        }
    }
}
