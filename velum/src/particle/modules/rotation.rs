// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{InitModule, ParticleMask, UpdateModule, sample_uniform};
use crate::particle::data::{Access, ParticleView};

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

    fn init(&self, view: ParticleView<'_>)
    {
        let Some(Access::Write(rotations)) = view.rotation else
        {
            unreachable!("rotation must be writable");
        };
        for rotation in rotations
        {
            *rotation = sample_uniform(self.min, self.max);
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

    fn init(&self, view: ParticleView<'_>)
    {
        let Some(Access::Write(velocities)) = view.angular_velocity else
        {
            unreachable!("angular_velocity must be writable");
        };
        for velocity in velocities
        {
            *velocity = sample_uniform(self.min, self.max);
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

    fn update(&self, view: ParticleView<'_>, dt: f32)
    {
        let (Some(Access::Write(rotations)), Some(Access::Read(velocities))) =
            (view.rotation, view.angular_velocity)
        else
        {
            unreachable!("rotation and angular_velocity are required");
        };
        for (rotation, velocity) in rotations.iter_mut().zip(velocities)
        {
            *rotation += velocity * dt;
        }
    }
}
