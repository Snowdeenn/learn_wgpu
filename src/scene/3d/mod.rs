//! Branchement de la future scène 3D, sans contenu ni rendu pour le moment.
//! Initialiser les ressources dans `setup::setup_3d_scene`, puis ajouter les hooks
//! `update`, `window_event`, `resize` et `render` dans l'implémentation d'AppScene.
//! Les ressources restent disponibles lors des allers-retours entre 2D et 3D.

pub mod setup;

use super::{AppScene, SceneResult};
use crate::{backend::renderer::Frame, core::Resources};

/// Entry point for the future 3D scene.
/// Add state here and override AppScene's update/window_event/resize/render hooks.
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
        setup::setup_3d_scene(resources, format, resolution)
    }

    fn update(&mut self, _resources: &Resources, _dt: f32, _resolution: [u32; 2])
    {
    }

    fn render(&mut self, _resources: &Resources, _frame: &mut Frame<'_>, _scale_factor: f32) -> SceneResult
    {
        // Brancher ici le rendu de la future scène 3D.
        Ok(())
    }
}
