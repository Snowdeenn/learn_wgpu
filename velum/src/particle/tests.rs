// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::*;
use crate::particle::modules::TestParticle;
use crate::particle::{*, modules::*};

fn description() -> Arc<EffectDescription>
{
    Arc::new(EffectDescription
        {
            emitter: EmitterSettings::once(2),
            init_modules: vec![
            Box::new(RandomLifetime { min: 2.0, max: 2.0 }),
            Box::new(InitVelocity { min: 1.0, max: 1.0 }),
        ],
            update_modules: vec![Box::new(UpdateAge), Box::new(IntegratePosition)],
            render_modules: vec![Box::new(RenderGeometry {
            object: crate::particle::modules::test_object(),
            encode: crate::particle::modules::test_encode,
        })],
        })
}

fn positions(effect: &ParticleEffect) -> Vec<[f32; 2]>
{
    let mut positions = Vec::new();
    with_prepared_effect(effect, |output|
        {
            positions.extend(output.instances::<TestParticle>().map(|instance| instance.render.offset));
        });
    positions
}

#[test]
fn autonomous_effect_clone_shares_state_and_last_owner_destroys_instance()
{
    let desc             = description();
    let weak_description = Arc::downgrade(&desc);
    let effect           = create_effect(desc, [10.0, 20.0]);
    let weak             = Arc::downgrade(&effect.inner);
    let clone            = effect.clone();
    pause_effect(&clone);
    assert!(!effect_state(&effect).active);
    move_effect(&clone, [30.0, 40.0]);
    assert_eq!(effect_state(&effect).position, [30.0, 40.0]);
    drop(effect);
    assert!(weak.upgrade().is_some());
    drop(clone);
    assert!(weak.upgrade().is_none());
    assert!(weak_description.upgrade().is_none());
}

#[test]
fn individual_simulation_and_pause_preserve_last_prepared_output()
{
    let effect = create_effect(description(), [10.0, 20.0]);
    update_effect(&effect, 0.5);
    assert_eq!(effect_state(&effect).alive_count, 2);
    prepare_effect(&effect);
    assert_eq!(positions(&effect), [[10.5, 20.5]; 2]);
    pause_effect(&effect);
    move_effect(&effect, [100.0; 2]);
    update_effect(&effect, 10.0);
    prepare_effect(&effect);
    assert_eq!(positions(&effect), [[10.5, 20.5]; 2]);
    resume_effect(&effect);
    update_effect(&effect, 0.5);
    prepare_effect(&effect);
    assert_eq!(positions(&effect), [[11.0, 21.0]; 2]);
    update_effect(&effect, 1.0);
    prepare_effect(&effect);
    assert_eq!(effect_state(&effect).alive_count, 0);
    assert!(positions(&effect).is_empty());
}

#[test]
fn registration_prevents_duplicates_and_multiple_system_membership()
{
    let mut first  = ParticleSystem::default();
    let mut second = ParticleSystem::default();
    let effect     = create_effect(description(), [0.0; 2]);
    assert!(register_effect(&mut first, &effect));
    assert!(!register_effect(&mut first, &effect.clone()));
    assert!(!register_effect(&mut second, &effect));
    assert!(!unregister_effect(&mut second, &effect));
    assert_eq!(first.effects.len(), 1);
    assert!(unregister_effect(&mut first, &effect));
    assert!(!unregister_effect(&mut first, &effect));
    assert!(first.effects.is_empty());
    assert!(register_effect(&mut second, &effect));
    drop(second);
    assert!(register_effect(&mut first, &effect));
}

#[test]
fn collective_simulation_is_isolated_and_does_not_double_update_duplicates()
{
    let mut first  = ParticleSystem::default();
    let mut second = ParticleSystem::default();
    let a          = spawn_effect(&mut first, description(), [0.0; 2]);
    let b          = spawn_effect(&mut second, description(), [20.0; 2]);
    assert!(!register_effect(&mut first, &a));
    update_effects(&mut first, 0.5);
    prepare_effects(&mut first);
    assert_eq!(positions(&a), [[0.5; 2]; 2]);
    assert_eq!(effect_state(&b).alive_count, 0);
    pause_effect(&a);
    update_effects(&mut first, 10.0);
    prepare_effects(&mut first);
    let mut count = 0;
    for_each_prepared_effect(&mut first, |output| count += output.len());
    assert_eq!(count, 2);
    resume_effect(&a);
    update_effects(&mut second, 1.0);
    prepare_effects(&mut second);
    assert_eq!(positions(&b), [[21.0; 2]; 2]);
    assert_eq!(positions(&a), [[0.5; 2]; 2]);
    unregister_effect(&mut first, &a);
    update_effects(&mut first, 10.0);
    update_effect(&a, 0.5);
    prepare_effect(&a);
    assert_eq!(positions(&a), [[1.0; 2]; 2]);
}

#[test]
fn every_collective_operation_prunes_expired_weak_references()
{
    let mut system = ParticleSystem::default();
    let effect     = spawn_effect(&mut system, description(), [0.0; 2]);
    let clone      = effect.clone();
    drop(effect);
    update_effects(&mut system, 0.0);
    assert_eq!(system.effects.len(), 1);
    drop(clone);
    update_effects(&mut system, 0.0);
    assert!(system.effects.is_empty());
    drop(spawn_effect(&mut system, description(), [0.0; 2]));
    prepare_effects(&mut system);
    assert!(system.effects.is_empty());
    drop(spawn_effect(&mut system, description(), [0.0; 2]));
    for_each_prepared_effect(&mut system, |_| panic!("Expired effect visited"));
    assert!(system.effects.is_empty());
    drop(spawn_effect(&mut system, description(), [0.0; 2]));
    let live = create_effect(description(), [0.0; 2]);
    register_effect(&mut system, &live);
    assert_eq!(system.effects.len(), 1);
    drop(live);
    let other = create_effect(description(), [0.0; 2]);
    unregister_effect(&mut system, &other);
    assert!(system.effects.is_empty());
}

#[test]
fn callbacks_can_control_effect_and_nested_visits_skip_borrowed_output()
{
    let effect = create_effect(description(), [0.0; 2]);
    update_effect(&effect, 0.0);
    prepare_effect(&effect);
    with_prepared_effect(&effect, |output|
        {
            pause_effect(&effect);
            assert!(!effect_state(&effect).active);
            with_prepared_effect(&effect, |_| panic!("Output already borrowed"));
            output.instances_mut::<TestParticle>().nth(0).unwrap().render.depth = 7.0;
        });
    with_prepared_effect(&effect, |
            output
        | assert_eq!(output.instances::<TestParticle>().nth(0).unwrap().render.depth, 7.0));
}

#[test]
fn callback_unwind_restores_output_without_poisoning_simulation()
{
    let effect = create_effect(description(), [0.0; 2]);
    update_effect(&effect, 0.0);
    prepare_effect(&effect);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
            {
                with_prepared_effect(&effect, |_| panic!("Visitor failed"));
            }));
    assert!(result.is_err());
    assert_eq!(positions(&effect).len(), 2);
    pause_effect(&effect);
}

#[test]
fn newer_preparation_during_visit_is_not_overwritten()
{
    let effect = create_effect(description(), [0.0; 2]);
    update_effect(&effect, 0.0);
    prepare_effect(&effect);
    with_prepared_effect(&effect, |output|
        {
            update_effect(&effect, 0.5);
            prepare_effect(&effect);
            assert_eq!(output.instances::<TestParticle>().nth(0).unwrap().render.offset, [0.0; 2]);
        });
    assert_eq!(positions(&effect), [[0.5; 2]; 2]);
}

#[test]
fn distinct_effects_can_simulate_on_separate_threads()
{
    fn send_sync<T: Send + Sync>()
    {
    }
    send_sync::<ParticleEffect>();
    send_sync::<ParticleSystem>();
    let a = create_effect(description(), [0.0; 2]);
    let b = create_effect(description(), [10.0; 2]);
    std::thread::scope(|scope|
        {
            scope.spawn(|| update_effect(&a, 0.5));
            scope.spawn(|| update_effect(&b, 1.0));
        });
    prepare_effect(&a);
    prepare_effect(&b);
    assert_eq!(positions(&a), [[0.5; 2]; 2]);
    assert_eq!(positions(&b), [[11.0; 2]; 2]);
}

#[test]
fn scene_render_data_stores_system_without_owning_its_effects()
{
    let mut scene = crate::api::scene::Scene
    {
        renderer: crate::api::scene_renderer::SceneRenderer::new(),
        data:     crate::api::scene::RenderData::new(),
    };
    let mut system = ParticleSystem::default();
    let effect     = spawn_effect(&mut system, description(), [5.0; 2]);
    let id         = scene.data.insert(system);
    let system     = scene.data.get_mut(id).unwrap();
    update_effects(system, 0.5);
    prepare_effects(system);
    assert_eq!(positions(&effect), [[5.5; 2]; 2]);
    let weak = Arc::downgrade(&effect.inner);
    drop(scene);
    assert!(weak.upgrade().is_some());
    let mut other = ParticleSystem::default();
    assert!(register_effect(&mut other, &effect));
    drop(effect);
    assert!(weak.upgrade().is_none());
    prepare_effects(&mut other);
    assert!(other.effects.is_empty());
}

#[test]
fn visit_prunes_effect_when_callback_releases_last_application_owner()
{
    let mut system = ParticleSystem::default();
    let mut owner  = Some(spawn_effect(&mut system, description(), [0.0; 2]));
    let weak       = Arc::downgrade(&owner.as_ref().unwrap().inner);
    for_each_prepared_effect(&mut system, |_|
        {
            owner.take();
        });
    assert!(weak.upgrade().is_none());
    assert!(system.effects.is_empty());
}
#[cfg(feature="profiling-metrics")]
#[test]
fn particle_metrics_sample_each_effect()
{
    use crate::profiling::{self, metrics};
    let mut session = profiling::create_session(profiling::ProfilingConfig::FULL);
    let a           = create_effect(description(), [0.0; 2]);
    let b           = create_effect(description(), [0.0; 2]);
    profiling::with_context(profiling::session_context(&session), ||
        {
            update_effect(&a, 0.5);
            update_effect(&b, 0.5);
            update_effect(&a, 2.0);
        });
    profiling::publish_current();
    profiling::collect(&mut session);
    let m        = metrics::builtin::catalog().unwrap();
    let snapshot = metrics::snapshot(&session);
    assert_eq!(snapshot.exact_counter(m.spawned), Some(metrics::elements(4)));
    assert_eq!(snapshot.exact_counter(m.expired), Some(metrics::elements(2)));
    let live = snapshot.histogram(m.particle_alive).unwrap();
    assert_eq!((live.count,live.sum), (3,4));
}
