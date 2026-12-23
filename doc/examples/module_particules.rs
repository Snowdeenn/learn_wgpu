//! Module de simulation implémenté depuis une crate externe.
use velum::particle::ParticleData;
use velum::particle::modules::{ParticleMask, UpdateModule};

pub struct Wind
{
    pub acceleration: [f32; 2],
}

impl UpdateModule for Wind
{
    fn read_mask(&self) -> u32
    {
        0
    }
    fn write_mask(&self) -> u32
    {
        ParticleMask::VELOCITY
    }

    fn update(&self, data: &mut ParticleData, dt: f32)
    {
        for velocity in data.velocities_mut()
        {
            velocity[0] += self.acceleration[0] * dt;
            velocity[1] += self.acceleration[1] * dt;
        }
    }
}
