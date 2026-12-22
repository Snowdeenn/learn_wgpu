// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::ops::Range;

use super::{InitModule, ParticleMask, UpdateModule, sample_uniform};
use crate::collections::Query;
use crate::particle::{ParticleData, type_data::{AngularVelocity, Rotation}};

/// Initial orientation in radians. Equal bounds give a fixed orientation.
pub struct InitRotation
{
    pub min: f32,
    pub max: f32,
}

impl InitModule for InitRotation
{
    fn write_mask(&self) -> u32
    {
        ParticleMask::ROTATION
    }

    fn init(&self, data: &mut ParticleData, range: Range<usize>)
    {
        let rotations = Query::<&mut Rotation>::new().fetch(&mut data.data);
        for rotation in &mut rotations[range]
        {
            rotation.0 = sample_uniform(self.min, self.max);
        }
    }
}

/// Angular velocity in radians per second.
pub struct InitAngularVelocity
{
    pub min: f32,
    pub max: f32,
}

impl InitModule for InitAngularVelocity
{
    fn write_mask(&self) -> u32
    {
        ParticleMask::ANGULAR_VELOCITY
    }

    fn init(&self, data: &mut ParticleData, range: Range<usize>)
    {
        let velocities = Query::<&mut AngularVelocity>::new().fetch(&mut data.data);
        for velocity in &mut velocities[range]
        {
            velocity.0 = sample_uniform(self.min, self.max);
        }
    }
}

pub struct IntegrateRotation;

impl UpdateModule for IntegrateRotation
{
    fn read_mask(&self) -> u32
    {
        ParticleMask::ANGULAR_VELOCITY
    }
    fn write_mask(&self) -> u32
    {
        ParticleMask::ROTATION
    }

    fn update(&self, data: &mut ParticleData, dt: f32)
    {
        let (rotations, velocities) = Query::<(&mut Rotation, &AngularVelocity)>::new().fetch(&mut data.data);
        for (rotation, velocity) in rotations.iter_mut().zip(velocities)
        {
            rotation.0 += velocity.0 * dt;
        }
    }
}
