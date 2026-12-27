//! Construction sans initialisation GPU ; la géométrie est fournie par l'hôte.
use std::sync::Arc;

use velum::backend::{GpuInstance, RenderObject};
use velum::particle::{self, EffectDescription, ParticleEffect, ParticleSystem, EmitterSettings};
use velum::particle::modules::*;

pub fn explosion<T: GpuInstance, F: Fn(ParticleSample) -> T + Send + Sync + 'static>(
    object: RenderObject,
    encode: F,
) -> Arc<EffectDescription>
{
    Arc::new(EffectDescription
        {
            emitter: EmitterSettings::once(100),
            init_modules: vec![
            Box::new(RandomLifetime { min: 0.5, max: 1.5 }),
            Box::new(InitPosition {
                shape: PositionShape::Circle { center: [0.0; 2], radius: 2.0 },
                region: SpawnRegion::Volume,
            }),
            Box::new(RadialVelocity { center: [0.0; 2], min_speed: 20.0, max_speed: 80.0 }),
            Box::new(InitScale { min: 2.0, max: 4.0 }),
            Box::new(InitColor { min: 0.5, max: 1.0 }),
        ],
            update_modules: vec![
            Box::new(UpdateAge),
            Box::new(Gravity { acceleration: [0.0, -30.0] }),
            Box::new(Drag { coefficient: 0.5 }),
            Box::new(IntegratePosition),
            Box::new(ScaleOverLifetime { start: [3.0; 2], end: [0.0; 2] }),
        ],
            render_modules: vec![Box::new(RenderGeometry { object, encode })],
        })
}

#[derive(Default)]
pub struct ParticleEffects
{
    pub current: Option<ParticleEffect>,
}

impl ParticleEffects
{
    pub fn spawn(&mut self, system: &mut ParticleSystem, description: Arc<EffectDescription>, position: [f32; 2])
    {
        self.current = Some(particle::spawn_effect(system, description, position));
    }

    pub fn remove(&mut self)
    {
        self.current.take();
    }
}

pub fn local_step(description: Arc<EffectDescription>, dt: f32) -> usize
{
    let effect = particle::create_effect(description, [0.0; 2]);
    particle::update_effect(&effect, dt);
    particle::prepare_effect(&effect);
    let mut count = 0;
    particle::with_prepared_effect(&effect, |output| count = output.len());
    count
}
