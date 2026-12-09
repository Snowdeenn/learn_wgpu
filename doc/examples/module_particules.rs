//! Module de simulation implémenté depuis une crate externe.
use velum::particle::{Access, ParticleView};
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

    fn update(&self, view: ParticleView<'_>, dt: f32)
    {
        let Some(Access::Write(velocities)) = view.velocity else
        {
            unreachable!("Le masque doit demander velocity en écriture");
        };
        for velocity in velocities
        {
            velocity[0] += self.acceleration[0] * dt;
            velocity[1] += self.acceleration[1] * dt;
        }
    }
}
