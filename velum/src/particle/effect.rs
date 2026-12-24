// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::sync::{Arc, Weak};

use crate::collections::Query;
use crate::particle::modules::RenderModuleOutput;
use crate::particle::type_data::{CurrLifetime, Lifetime, Position, Trail};

use super::data::ParticleData;
use super::emitter::{EmitterInstance, EmitterSettings};
use super::modules::{InitModule, RenderModule, UpdateModule};

pub struct EffectDescription
{
    pub emitter:        EmitterSettings,
    pub init_modules:   Vec<Box<dyn InitModule>>,
    pub update_modules: Vec<Box<dyn UpdateModule>>,
    pub render_modules: Vec<Box<dyn RenderModule>>,
}

pub struct EffectInstance
{
    description:       Arc<EffectDescription>,
    position:          [f32; 2],
    emitter:           EmitterInstance,
    particles:         ParticleData,
    alive_count:       usize,
    render_output:     Option<RenderModuleOutput>,
    pub(super) system: Weak<()>,
    trail_capacity:    usize,
    active:            bool,
}

impl EffectInstance
{
    pub fn new(description: Arc<EffectDescription>, position: [f32; 2]) -> Self
    {
        let count     = description.emitter.count as usize;
        let emitter   = EmitterInstance::new(&description.emitter);
        let particles = ParticleData::new(count);
        let trail_capacity = description
            .render_modules
            .iter()
            .map(|module| module.trail_capacity())
            .max()
            .unwrap_or(0);

        EffectInstance
        {
            description,
            position,
            emitter,
            particles,
            alive_count:   0,
            render_output: Some(RenderModuleOutput::default()),
            system:        Weak::new(),
            trail_capacity,
            active: true,
        }
    }

    pub(super) fn move_pos(&mut self, position: [f32; 2])
    {
        self.position = position;
    }

    pub(super) fn set_active(&mut self, active: bool)
    {
        self.active = active;
    }

    pub(super) fn is_active(&self) -> bool
    {
        self.active
    }

    pub fn update(&mut self, dt: f32)
    {
        if !dt.is_finite()
            || dt < 0.0
        {
            return;
        }

        let requested = self.emitter.tick(dt) as usize;
        self.spawn_particles(requested);

        for module in &self.description.update_modules
        {
            module.update(&mut self.particles, dt);
        }

        self.kill_expired_particles();
        if dt > 0.0
        {
            self.record_trails();
        }
    }

    fn record_trails(&mut self)
    {
        if self.trail_capacity == 0
        {
            return;
        }
        let (trail, pos) = Query::<(&mut Trail, &Position)>::new().fetch(&mut self.particles.data);
        for (history, &position) in trail[..self.alive_count]
            .iter_mut()
            .zip(pos[..self.alive_count].iter())
        {
            if history.0.back() == Some(&position.0)
            {
                continue;
            }
            while history.0.len() >= self.trail_capacity
            {
                history.0.pop_front();
            }
            history.0.push_back(position.0);
        }
    }

    fn spawn_particles(&mut self, requested: usize)
    {
        let particles = &mut self.particles;
        let start     = particles.len();
        let end       = start + requested.min(particles.count.saturating_sub(start));

        crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter, elements};
            counter::increment(b.spawn_requested, elements(requested as u64));
            counter::increment(b.rejected, elements((requested - (end - start)) as u64));
        }));
        if start == end
        {
            return;
        }

        for _ in start..end
        {
            particles.push_spawn_row();
        }

        for module in &self.description.init_modules
        {
            module.init(particles, start..end);
        }

        let (positions, trails) =
            Query::<(&mut Position, &mut Trail)>::new().fetch(&mut particles.data);
        for (position, trail) in positions[start..end].iter_mut().zip(&mut trails[start..end])
        {
            position.0[0] += self.position[0];
            position.0[1] += self.position[1];
            if self.trail_capacity > 0
            {
                trail.0.push_back(position.0);
            }
        }
        self.alive_count = end;
        crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter, elements};
            counter::increment(b.spawned, elements((end - start) as u64));
        }));
    }

    fn kill_expired_particles(&mut self)
    {
        let storage   = &mut self.particles.data;
        let mut index = 0;
        while index < storage.len()
        {
            let expired =
            {
                let (ages, lifetimes) = Query::<(&CurrLifetime, &Lifetime)>::new().fetch(&*storage);
                ages[index].0 >= lifetimes[index].0
            };

            if expired
            {
                storage.swap_remove(index);
            }
            else
            {
                index += 1;
            }
        }
        crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter, elements, histogram};
            counter::increment(b.expired, elements(self.alive_count.saturating_sub(storage.len()) as u64));
            histogram::observe(b.particle_alive, elements(storage.len() as u64));
            histogram::observe(b.particle_capacity, elements(self.particles.count as u64));
        }));
        self.alive_count = storage.len();
    }

    pub fn prepare(&mut self) -> &mut RenderModuleOutput
    {
        let output = self.render_output.get_or_insert_with(RenderModuleOutput::default);
        output.clear();

        for module in &self.description.render_modules
        {
            module.prepare(&self.particles, output);
        }
        output
    }

    pub(super) fn take_render_output(&mut self) -> Option<RenderModuleOutput>
    {
        self.render_output.take()
    }

    pub(super) fn restore_render_output(&mut self, output: RenderModuleOutput)
    {
        // A prepare during the visit takes precedence over the borrowed output.
        if self.render_output.is_none()
        {
            self.render_output = Some(output);
        }
    }

    pub(super) fn state(&self) -> super::EffectState
    {
        super::EffectState
        {
            active:      self.active,
            position:    self.position,
            alive_count: self.alive_count,
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::particle::modules::{InitPos, RandomLifetime};

    #[test]
    fn radial_initialization_reads_local_positions_before_world_offset()
    {
        use crate::particle::modules::*;
        let description = Arc::new(EffectDescription
            {
                emitter: EmitterSettings::once(1),
                init_modules: vec![
                Box::new(InitPosition {
                    shape: PositionShape::Point([3.0, 4.0]),
                    region: SpawnRegion::Volume,
                }),
                Box::new(RadialVelocity {
                    center: [0.0; 2],
                    min_speed: 5.0,
                    max_speed: 5.0,
                }),
                Box::new(RandomLifetime {
                    min: 10.0,
                    max: 10.0,
                }),
            ],
                update_modules: vec![Box::new(IntegratePosition)],
                render_modules: vec![],
            });
        let mut effect = EffectInstance::new(description, [100.0, 200.0]);
        effect.update(1.0);
        assert_eq!(effect.particles.data.column::<2>()[0].0, [3.0, 4.0]);
        assert_eq!(effect.particles.data.column::<0>()[0].0, [106.0, 208.0]);
    }

    #[test]
    fn histories_and_rotation_follow_compaction_and_reset_on_respawn()
    {
        use crate::particle::modules::*;
        let description = Arc::new(EffectDescription
            {
                emitter: EmitterSettings::once(2),
                init_modules: vec![Box::new(RandomLifetime {
                min: 10.0,
                max: 10.0,
            })],
                update_modules: vec![Box::new(UpdateAge), Box::new(IntegratePosition)],
                render_modules: vec![Box::new(RenderTrail {
                object: crate::particle::modules::test_object(),
            encode: crate::particle::modules::test_encode,
                max_points: 3,
                width: 1.0,
            })],
            });
        let mut first  = EffectInstance::new(description.clone(), [0.0; 2]);
        let mut second = EffectInstance::new(description, [100.0; 2]);
        first.update(0.0);
        second.update(0.0);
        first.particles.data.column_mut::<2>()[1].0 = [2.0, 0.0];
        first.particles.data.column_mut::<7>()[1].0 = 1.5;
        first.particles.data.column_mut::<8>()[1].0 = 3.0;
        first.particles.data.column_mut::<4>()[0].0 = 0.5;
        first.update(1.0);
        assert_eq!(first.alive_count, 1);
        assert_eq!(first.particles.data.column::<7>()[0].0, 1.5);
        assert_eq!(first.particles.data.column::<8>()[0].0, 3.0);
        assert_eq!(
            first.particles.data.column::<9>()[0].0.iter().copied().collect::<Vec<_>>(),
            [[0.0, 0.0], [2.0, 0.0]]
        );
        let history = first.particles.data.column::<9>()[0].0.clone();
        first.prepare();
        first.prepare();
        assert_eq!(first.particles.data.column::<9>()[0].0, history);
        first.update(1.0);
        first.update(1.0);
        assert_eq!(
            first.particles.data.column::<9>()[0].0.iter().copied().collect::<Vec<_>>(),
            [[2.0, 0.0], [4.0, 0.0], [6.0, 0.0]]
        );
        assert_eq!(
            second.particles.data.column::<9>()[0].0
                .iter()
                .copied()
                .collect::<Vec<_>>(),
            [[100.0, 100.0]]
        );
        first.particles.data.column_mut::<5>()[0].0 = 10.0;
        first.kill_expired_particles();
        first.spawn_particles(2);
        assert!(first.particles.data.column::<7>().iter().map(|value| value.0).eq([0.0; 2]));
        assert!(first.particles.data.column::<8>().iter().map(|value| value.0).eq([0.0; 2]));
        for trail in first.particles.data.column::<9>()
        {
            assert_eq!(trail.0.iter().copied().collect::<Vec<_>>(), [[0.0, 0.0]]);
        }
    }

    #[test]
    fn spawn_position_offsets_local_initial_positions_once()
    {
        let description = Arc::new(EffectDescription
            {
                emitter: EmitterSettings::once(1),
                init_modules: vec![
                Box::new(InitPos { min: 2.0, max: 2.0 }),
                Box::new(RandomLifetime { min: 1.0, max: 1.0 }),
            ],
                update_modules: vec![],
                render_modules: vec![],
            });
        let mut first  = EffectInstance::new(description.clone(), [100.0, -50.0]);
        let mut second = EffectInstance::new(description, [-10.0, 20.0]);
        first.update(0.0);
        second.update(0.0);
        assert_eq!(first.particles.data.column::<0>()[0].0, [102.0, -48.0]);
        assert_eq!(second.particles.data.column::<0>()[0].0, [-8.0, 22.0]);

        first.update(0.1);
        assert_eq!(first.particles.data.column::<0>()[0].0, [102.0, -48.0]);
    }
}
