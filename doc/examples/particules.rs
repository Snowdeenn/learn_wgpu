//! Construction sans initialisation GPU ; le mesh est fourni par l'hôte.
use std::sync::Arc;
use new_collection::Id;
use velum::backend::shape::MeshResource;
use velum::particle::{self, EffectDescription, EffectInstance, EmitterSettings};
use velum::particle::modules::*;
use velum::{OwnedResource, SharedResource};

pub fn explosion(mesh: SharedResource<Id<MeshResource>>) -> Arc<EffectDescription>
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
            render_modules: vec![Box::new(RenderShape { mesh: mesh.id(), indices: 0..6 }.with_resource(mesh))],
        })
}

#[derive(Default)]
pub struct ParticleEffects
{
    pub current: Option<OwnedResource<Id<EffectInstance>>>,
}

impl ParticleEffects
{
    pub fn spawn(&mut self, description: Arc<EffectDescription>, position: [f32; 2])
    {
        self.current = Some(particle::spawn_effect(description, position));
    }

    pub fn remove(&mut self)
    {
        self.current.take();
    }
}

pub fn local_step(description: Arc<EffectDescription>, dt: f32) -> usize
{
    let mut effect = EffectInstance::new(description, [0.0; 2]);
    effect.update(dt);
    effect.prepare().shapes().len()
}
