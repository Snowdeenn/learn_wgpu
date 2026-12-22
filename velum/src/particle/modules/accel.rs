// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::ops::Range;

use super::{InitModule, ParticleMask, sample_uniform};
use crate::{collections::Query, particle::{ParticleData, type_data::Accel}};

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

    fn init(&self, data: &mut ParticleData, range: Range<usize>)
    {
        let values = Query::<&mut Accel>::new().fetch(&mut data.data);
        for value in &mut values[range]
        {
            value.0 = sample_uniform(self.min, self.max);
        }
    }
}
