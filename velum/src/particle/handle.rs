// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::sync::{Arc, Mutex};

use super::{EffectDescription, EffectInstance, modules::RenderModuleOutput};

/// Shared owner of an autonomous simulation. Cloning shares, rather than copies, it.
#[derive(Clone)]
pub struct ParticleEffect
{
    pub(super) inner: Arc<Mutex<EffectInstance>>,
}

/// A copy of the effect's current simulation state, without retaining its lock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectState
{
    pub active:      bool,
    pub position:    [f32; 2],
    pub alive_count: usize,
}

pub fn create_effect(description: Arc<EffectDescription>, position: [f32; 2]) -> ParticleEffect
{
    ParticleEffect
    {
        inner: Arc::new(Mutex::new(EffectInstance::new(description, position)))
    }
}

pub fn pause_effect(effect: &ParticleEffect)
{
    effect.inner.lock().unwrap().set_active(false);
}

pub fn resume_effect(effect: &ParticleEffect)
{
    effect.inner.lock().unwrap().set_active(true);
}

/// Moves the emitter; particles already emitted keep their world positions.
pub fn move_effect(effect: &ParticleEffect, position: [f32; 2])
{
    effect.inner.lock().unwrap().move_pos(position);
}

pub fn effect_state(effect: &ParticleEffect) -> EffectState
{
    effect.inner.lock().unwrap().state()
}

pub fn update_effect(effect: &ParticleEffect, dt: f32)
{
    let mut instance = effect.inner.lock().unwrap();
    if instance.is_active()
    {
        instance.update(dt);
    }
}

pub fn prepare_effect(effect: &ParticleEffect)
{
    let mut instance = effect.inner.lock().unwrap();
    if instance.is_active()
    {
        instance.prepare();
    }
}

/// Visits the last output without holding the simulation lock.
///
/// Nested/concurrent visits skip an output already being visited. Changes are
/// restored even on unwind, unless a newer preparation replaced that output.
/// Control functions can safely be called from the callback. Modules themselves
/// run under the effect lock and must not reenter the same effect's API.
pub fn with_prepared_effect(effect: &ParticleEffect, visit: impl FnOnce(&mut RenderModuleOutput))
{
    struct OutputLease<'a>
    {
        effect: &'a ParticleEffect,
        output: Option<RenderModuleOutput>,
    }
    impl Drop for OutputLease<'_>
    {
        fn drop(&mut self)
        {
            if let Some(output) = self.output.take()
            {
                self.effect.inner.lock().unwrap().restore_render_output(output);
            }
        }
    }

    let output = effect.inner.lock().unwrap().take_render_output();
    let mut lease = OutputLease
    {
        effect,
        output
    };
    if let Some(output) = lease.output.as_mut()
    {
        visit(output);
    }
}
