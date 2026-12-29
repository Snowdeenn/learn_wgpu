use super::instance::Dummy;
use crate::api::scene::{RenderDataId, SceneId};
use crate::api::scene_renderer::EffectId;
use crate::backend::buffer::{Buffer, Index, StorageVertex, Uniform};
use std::sync::Arc;
use crate::geometry::Vertex;
use glam::Mat4;

use crate::backend;
use crate::backend::pipeline::RenderPipeline;

crate::unique_resource!(CamBuffer, Buffer<Mat4, Uniform>);
crate::unique_resource!(VertexBuffer, Buffer<Vertex, StorageVertex>);
crate::unique_resource!(IndexBuffer, Buffer<u32, Index>);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ScenePipeline
{
    #[default]
    Mesh,
    Texture,
}

pub type InstanceData = crate::backend::instances::InstanceData<Dummy>;
crate::unique_resource!(IndexCount, u32);
crate::unique_resource!(RectGeometry, Arc<backend::Geometry>);
crate::unique_resource!(CircleGeometry, Arc<backend::Geometry>);
crate::unique_resource!(TriangleGeometry, Arc<backend::Geometry>);

pub struct SceneRendering
{
    pub window_targets: Vec<backend::target::RenderTarget>,
    pub scene:          SceneId,
    pub mode:           RenderDataId<ScenePipeline>,
    pub instances:      RenderDataId<InstanceData>,
    pub particles:      RenderDataId<crate::particle::ParticleSystem>,
    pub text_batch:     backend::text::TextBatch,
    pub texts:          RenderDataId<Vec<backend::text::Text>>,
    pub blur:           EffectId,
    pub composition:    RenderDataId<crate::effects::composite::CompositeEffect>,
}

pub struct ParticleControls
{
    pub effect: crate::particle::ParticleEffect,
}

#[derive(Clone)]
pub struct ScenePipelines
{
    pub camera:        backend::BindingSet,
    pub mesh:          RenderPipeline,
    pub texture:       RenderPipeline,
    pub texture_array: RenderPipeline,
}

/// Persistent materials used by the scene's object phase.
pub struct SceneMaterials
{
    pub mesh:    backend::Material,
    pub sprites: std::collections::HashMap<backend::texture::TextureAsset, backend::Material>,
}

/// Reusable projection scratch and allocator for each scene GPU format.
pub type SceneUploader<T> = backend::instances::InstanceUploader<
    T, velum::memory::Elements<velum::validation::Const<1024>>,
>;
