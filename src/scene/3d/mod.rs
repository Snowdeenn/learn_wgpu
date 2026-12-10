//! Scène 3D : cube coloré animé, caméra perspective et test de profondeur.

pub mod setup;
pub mod render;

use velum::backend::buffer;

use super::{AppScene, SceneResult};
use crate::{backend::renderer::Frame, core::Resources, scene::d3::setup::Scene3dData};

/// Scène de démonstration du rendu 3D.
pub struct Scene3D;

impl AppScene for Scene3D
{
    fn initialize(
        &mut self,
        resources: &mut Resources,
        format: wgpu::TextureFormat,
        resolution: [u32; 2],
    ) -> SceneResult
    {
        let mut velum = velum::Velum::new();
        setup::setup_3d_scene(&mut velum, resources, format, resolution)?;
        resources.insert(velum);
        Ok(())
    }

    fn update(&mut self, resources: &Resources, dt: f32, _resolution: [u32; 2])
    {
        let mut scene_data = resources.write_resource::<Scene3dData>();
        scene_data.cube_angle += dt * 0.5;
        let rota = math::Mat4::rotation_y(scene_data.cube_angle);

        buffer::write_buffer(&scene_data.cube_transform, 0, &[rota]);
    }

    fn render(&mut self, resources: &Resources, frame: &mut Frame<'_>, _scale_factor: f32) -> SceneResult
    {
        super::d3::render::render(resources, frame)?;
        Ok(())
    }
}
