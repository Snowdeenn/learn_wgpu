// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{ParticleMask, UpdateModule};
use crate::collections::Query;
use crate::particle::{ParticleData, type_data::{Color, CurrLifetime, Lifetime, Scale}};

pub(super) fn normalized_age(age: f32, lifetime: f32) -> f32
{
    if lifetime > 0.0
    {
        (age / lifetime).clamp(0.0, 1.0)
    }
    else
    {
        1.0
    }
}

pub struct ColorOverLifetime
{
    pub start: [f32; 4],
    pub end:   [f32; 4],
}

impl UpdateModule for ColorOverLifetime
{
    fn read_mask(&self) -> u32
    {
        ParticleMask::CURR_LIFETIME | ParticleMask::LIFETIME
    }
    fn write_mask(&self) -> u32
    {
        ParticleMask::COLOR
    }
    fn update(&self, data: &mut ParticleData, _dt: f32)
    {
        let (ages, lifetimes, colors) =
            Query::<(&CurrLifetime, &Lifetime, &mut Color)>::new().fetch(&mut data.data);
        for ((age, lifetime), color) in ages.iter().zip(lifetimes).zip(colors)
        {
            let t = normalized_age(age.0, lifetime.0);
            color.0 = std::array::from_fn(|i| self.start[i] + (self.end[i] - self.start[i]) * t);
        }
    }
}

pub struct ScaleOverLifetime
{
    pub start: [f32; 2],
    pub end:   [f32; 2],
}

impl UpdateModule for ScaleOverLifetime
{
    fn read_mask(&self) -> u32
    {
        ParticleMask::CURR_LIFETIME | ParticleMask::LIFETIME
    }
    fn write_mask(&self) -> u32
    {
        ParticleMask::SCALE
    }
    fn update(&self, data: &mut ParticleData, _dt: f32)
    {
        let (ages, lifetimes, scales) =
            Query::<(&CurrLifetime, &Lifetime, &mut Scale)>::new().fetch(&mut data.data);
        for ((age, lifetime), scale) in ages.iter().zip(lifetimes).zip(scales)
        {
            let t = normalized_age(age.0, lifetime.0);
            scale.0 = std::array::from_fn(|i| self.start[i] + (self.end[i] - self.start[i]) * t);
        }
    }
}
