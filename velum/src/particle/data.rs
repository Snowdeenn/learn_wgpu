// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::collections::SoaStorage;
use super::type_data::*;

pub struct ParticleData
{
    pub(super) data: SoaStorage<(
        Position,
        Scale,
        Velocity,
        Accel,
        Lifetime,
        CurrLifetime,
        Color,
        Rotation,
        AngularVelocity,
        Trail,
    )>,
    pub count: usize,
}

impl ParticleData
{
    pub fn new(count: usize) -> Self
    {
        Self
        {
            data: SoaStorage::with_capacity(count),
            count,
        }
    }

    pub(super) fn push_spawn_row(&mut self)
    {
        self
            .data
            .push((
            Position([0.0; 2]),
            Scale([1.0; 2]),
            Velocity([0.0; 2]),
            Accel(0.0),
            Lifetime(0.0),
            CurrLifetime(0.0),
            Color([1.0; 4]),
            Rotation(0.0),
            AngularVelocity(0.0),
            Trail(Default::default()),
        ));
    }

    /// Mutable velocities of live particles for external update modules.

    pub fn velocities_mut(&mut self) -> impl Iterator<Item = &mut [f32; 2]>
    {
        crate::collections::Query::<&mut Velocity>::new()
            .fetch(&mut self.data)
            .iter_mut()
            .map(|velocity| &mut velocity.0)
    }

    pub fn len(&self) -> usize
    {
        self.data.len()
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub fn is_empty(&self) -> bool
    {
        self.data.is_empty()
    }

    // #[allow(
    //     dead_code,
    //     reason = "API du moteur conservee pour les autres scenes et modules."
    // )]
    // pub fn resize(&mut self, count: usize)
    // {
    //     self.data
    // }
}
