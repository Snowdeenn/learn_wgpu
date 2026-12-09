// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{InitModule, ParticleMask, UpdateModule, sample_uniform};
use crate::particle::data::{Access, ParticleView};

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

    fn init(&self, view: ParticleView<'_>)
    {
        let Some(Access::Write(lifetimes)) = view.lifetime else
        {
            unreachable!("Le moteur doit fournir le tableau lifetime en écriture");
        };

        for lifetime in lifetimes
        {
            *lifetime = sample_uniform(self.min, self.max);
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

    fn init(&self, view: ParticleView<'_>)
    {
        let Some(Access::Write(ages)) = view.curr_lifetime else
        {
            unreachable!("Le moteur doit fournir le tableau curr_lifetime en écriture");
        };

        ages.fill(0.0);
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

    fn update(&self, view: ParticleView<'_>, dt: f32)
    {
        let Some(Access::Write(ages)) = view.curr_lifetime else
        {
            unreachable!("Le moteur doit fournir le tableau curr_lifetime en écriture");
        };

        for age in ages
        {
            *age += dt;
        }
    }
}
