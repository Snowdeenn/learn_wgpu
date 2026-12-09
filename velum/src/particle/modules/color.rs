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
pub struct InitColor
{
    pub min: f32,
    pub max: f32,
}

impl InitModule for InitColor
{
    fn write_mask(&self) -> u32
    {
        ParticleMask::COLOR
    }

    fn init(&self, view: ParticleView<'_>)
    {
        let Some(Access::Write(values)) = view.color else
        {
            unreachable!("Le moteur doit fournir le tableau color en écriture");
        };

        // A voir si on choisi la couleur arbitrairement
        for value in values
        {
            for component in value
            {
                *component = sample_uniform(self.min, self.max);
            }
        }
    }
}
