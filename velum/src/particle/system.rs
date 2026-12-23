// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::sync::{Arc, Mutex, Weak};

use super::{EffectDescription, EffectInstance, ParticleEffect, create_effect, update_effect,
    prepare_effect, with_prepared_effect, modules::RenderModuleOutput};

/// A non-owning group of effects. An effect can belong to only one live system.
/// Dropping the system leaves its effects alive and available for registration elsewhere.
#[derive(Default)]
pub struct ParticleSystem
{
    effects:  Vec<Weak<Mutex<EffectInstance>>>,
    identity: Arc<()>,
}

impl ParticleSystem
{
    fn prune(&mut self)
    {
        self.effects.retain(|effect| effect.strong_count() > 0);
    }
}

/// Returns false for a duplicate or an effect belonging to another live system.
pub fn register_effect(system: &mut ParticleSystem, effect: &ParticleEffect) -> bool
{
    system.prune();
    let mut instance = effect.inner.lock().unwrap();
    if instance.system.upgrade().is_some()
    {
        return false;
    }
    instance.system = Arc::downgrade(&system.identity);
    system.effects.push(Arc::downgrade(&effect.inner));
    true
}

/// Detaches the effect without destroying it. Returns whether it was registered here.
pub fn unregister_effect(system: &mut ParticleSystem, effect: &ParticleEffect) -> bool
{
    system.prune();
    let mut instance = effect.inner.lock().unwrap();
    if !instance.system.ptr_eq(&Arc::downgrade(&system.identity))
    {
        return false;
    }
    system.effects.retain(|entry| !entry.ptr_eq(&Arc::downgrade(&effect.inner)));
    instance.system = Weak::new();
    true
}

pub fn spawn_effect(
    system: &mut ParticleSystem,
    description: Arc<EffectDescription>,
    position: [f32; 2]
) -> ParticleEffect
{
    let effect = create_effect(description, position);
    register_effect(system, &effect);
    effect
}

fn for_each_effect(system: &mut ParticleSystem, mut visit: impl FnMut(&ParticleEffect))
{
    system
        .effects
        .retain(|entry|
        {
            if let Some(inner) = entry.upgrade()
            {
                visit(&ParticleEffect
                    {
                        inner
                    });
                entry.strong_count() > 0
            }
            else
            {
                false
            }
        });
}

pub fn update_effects(system: &mut ParticleSystem, dt: f32)
{
    let _scope = crate::profile_scope!("particles.update");
    for_each_effect(system, |effect| update_effect(effect, dt));
}

pub fn prepare_effects(system: &mut ParticleSystem)
{
    let _scope = crate::profile_scope!("particles.prepare");
    for_each_effect(system, prepare_effect);
}

/// Visits paused effects too, preserving their last prepared image.
/// See `with_prepared_effect` for callback and concurrent visit semantics.
pub fn for_each_prepared_effect(system: &mut ParticleSystem, mut visit: impl FnMut(&mut RenderModuleOutput))
{
    for_each_effect(system, |effect| with_prepared_effect(effect, &mut visit));
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
