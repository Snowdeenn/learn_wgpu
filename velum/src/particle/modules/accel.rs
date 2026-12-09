// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{InitModule, ParticleMask, sample_uniform};
use crate::particle::data::{Access, ParticleView};

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub struct InitAccel
{
    pub min: f32,
    pub max: f32,
}

impl InitModule for InitAccel
{
    fn write_mask(&self) -> u32
    {
        ParticleMask::ACCEL
    }

    fn init(&self, view: ParticleView<'_>)
    {
        let Some(Access::Write(values)) = view.accel else
        {
            unreachable!("Le moteur doit fournir le tableau accel en écriture");
        };

        for value in values
        {
            *value = sample_uniform(self.min, self.max);
        }
    }
}
