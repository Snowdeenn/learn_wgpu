// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::ops::Range;

use super::{InitModule, ParticleMask, sample_uniform};
use crate::{collections::Query, particle::{ParticleData, type_data::Color}};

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

    fn init(&self, data: &mut ParticleData, range: Range<usize>)
    {
        let values = Query::<&mut Color>::new().fetch(&mut data.data);

        // A voir si on choisi la couleur arbitrairement
        for value in &mut values[range]
        {
            for component in value.0.iter_mut()
            {
                *component = sample_uniform(self.min, self.max);
            }
        }
    }
}
