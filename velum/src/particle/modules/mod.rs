// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Modules d’initialisation, simulation et extraction des particules.
//!
//! Les listes s’exécutent dans l’ordre d’insertion. Déclarer les canaux lus et
//! écrits avec [`ParticleMask`] ; seuls ces canaux sont présents dans la vue.
//! Les modules sont partagés entre les instances d’une description et exigent
//! `Send + Sync`. Les temps sont en secondes et les angles en radians.
//!
//! Les traits init/update sont extensibles depuis une autre crate. Les sorties
//! de rendu exposent des slices mais ne permettent pas d’ajouter des instances
//! depuis l’extérieur : les extracteurs intégrés restent nécessaires.

use std::ops::Range;

use crate::{backend::instances::Instance, particle::ParticleData};
use rand::distr::Distribution;

use crate::backend::{GpuInstance, InstanceSource, InstanceBinding, RenderObject, RenderPhase, RenderResult};

mod accel;
mod animated_sprite;
mod color;
mod forces;
mod lifetime;
mod over_lifetime;
mod position;
mod render;
mod rotation;
mod scale;
mod spawn;
#[cfg(test)]
mod tests;
mod trail;
mod velocity;

#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use animated_sprite::*;
pub use forces::*;
pub use over_lifetime::*;
pub use rotation::*;
pub use spawn::*;
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use trail::*;

#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use accel::InitAccel;
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use color::InitColor;
pub use lifetime::*;
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use position::*;
pub use render::*;
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use scale::*;
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use velocity::InitVelocity;

pub trait InitModule: Send + Sync
{
    fn read_mask(&self) -> u32
    {
        0
    }
    fn write_mask(&self) -> u32;
    fn init(&self, data: &mut ParticleData, range: Range<usize>);
}

pub trait UpdateModule: Send + Sync
{
    fn read_mask(&self) -> u32;
    fn write_mask(&self) -> u32;
    fn update(&self, data: &mut ParticleData, dt: f32);
}

pub trait RenderModule: Send + Sync
{
    /// Number of positions retained per particle by the effect, including its head.

    fn trail_capacity(&self) -> usize
    {
        0
    }
    fn read_mask(&self) -> u32;
    fn prepare(&self, data: &ParticleData, output: &mut RenderModuleOutput);
}

/// Attach persistent mesh/texture owners without changing historical module structs.
// pub struct RetainedRenderModule<M, H: crate::ResourceHandle>
// {
//     module: M,
//     _owner: crate::SharedResource<H>,
// }
// pub trait RenderModuleExt: RenderModule + Sized
// {
//     fn with_resource<H: crate::ResourceHandle + Send + Sync>(
//         self,
//         owner: crate::SharedResource<H>,
//     ) -> RetainedRenderModule<Self, H>
//     {
//         RetainedRenderModule
//         {
//             module: self,
//             _owner: owner,
//         }
//     }
// }
// impl<M: RenderModule> RenderModuleExt for M
// {
// }
// impl<M: RenderModule, H: crate::ResourceHandle + Send + Sync> RenderModule
//     for RetainedRenderModule<M, H>
// {
//     fn trail_capacity(&self) -> usize
//     {
//         self.module.trail_capacity()
//     }
//     fn read_mask(&self) -> u32
//     {
//         self.module.read_mask()
//     }
//     fn prepare(&self, data: &ParticleData, output: &mut RenderModuleOutput)
//     {
//         self.module.prepare(data, output);
//     }
// }

/// CPU attributes extracted for one drawable particle or trail segment.
/// This is input to an application's encoder, not a GPU buffer layout.
#[derive(Clone, Copy, Debug)]
pub struct ParticleSample
{
    pub position: [f32; 2],
    pub scale:    [f32; 2],
    pub color:    [f32; 4],
    pub rotation: f32,
    pub layer:    u32,
}

/// A particle's shader-specific GPU payload and owned render description.
#[derive(Clone)]
pub struct ParticleRenderInstance<T>
{
    pub render: T,
    pub object: RenderObject,
}
impl<T: GpuInstance> Instance for ParticleRenderInstance<T>
{
}
impl<T: GpuInstance> InstanceSource for ParticleRenderInstance<T>
{
    type Gpu = T;
    fn gpu_data(&self) -> T
    {
        self.render
    }
    fn binding() -> InstanceBinding
    {
        T::binding()
    }
}

trait ParticleBatch: Send + Sync
{
    fn as_any(&self) -> &dyn std::any::Any;
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
    fn len(&self) -> usize;
    fn submit(&self, phase: &mut RenderPhase) -> RenderResult<()>;
}
struct TypedParticleBatch<T: GpuInstance>(Vec<ParticleRenderInstance<T>>);
impl<T: GpuInstance> ParticleBatch for TypedParticleBatch<T>
{
    fn as_any(&self) -> &dyn std::any::Any
    {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any
    {
        self
    }
    fn len(&self) -> usize
    {
        self.0.len()
    }
    fn submit(&self, phase: &mut RenderPhase) -> RenderResult<()>
    {
        let Some(first) = self.0.first() else
        {
            return Ok(());
        };
        let allocator = crate::backend::buffer::BufferAllocator::new(first.object.material.context());
        let mut uploader = crate::backend::instances::InstanceUploader::<_, crate::memory::Elements<crate::validation::Const<1024>>>::new(&allocator);
        crate::backend::instances::submit_with(&mut uploader, &self.0, phase,
            |instance| Ok(instance.object.clone()))
    }
}

/// Ordered batches of independently typed GPU payloads. No standard shader layout is imposed.
#[derive(Default)]
pub struct RenderModuleOutput
{
    batches: Vec<Box<dyn ParticleBatch>>,
}
impl RenderModuleOutput
{
    pub fn len(&self) -> usize
    {
        self.batches.iter().map(|batch| batch.len()).sum()
    }
    pub fn is_empty(&self) -> bool
    {
        self.len() == 0
    }
    pub fn instances<T: GpuInstance>(&self) -> impl Iterator<Item = &ParticleRenderInstance<T>>
    {
        self
            .batches
            .iter()
            .filter_map(|batch| batch.as_any().downcast_ref::<TypedParticleBatch<T>>())
            .flat_map(|batch| batch.0.iter())
    }
    pub fn instances_mut<T: GpuInstance>(&mut self) -> impl Iterator<Item = &mut ParticleRenderInstance<T>>
    {
        self
            .batches
            .iter_mut()
            .filter_map(|batch| batch.as_any_mut().downcast_mut::<TypedParticleBatch<T>>())
            .flat_map(|batch| batch.0.iter_mut())
    }
    /// Adjacent payloads of the same type share an upload batch; insertion order is preserved.

    pub fn push<T: GpuInstance>(&mut self, instance: ParticleRenderInstance<T>)
    {
        if let Some(batch) = self
            .batches
            .last_mut()
            .and_then(|batch| batch.as_any_mut().downcast_mut::<TypedParticleBatch<T>>())
        {
            batch.0.push(instance);
        }
        else
        {
            self.batches.push(Box::new(TypedParticleBatch(vec![instance])));
        }
    }
    pub fn clear(&mut self)
    {
        self.batches.clear();
    }
    /// Each payload type supplies its own instance binding; sorting belongs to its object.

    pub fn submit(&self, phase: &mut RenderPhase) -> RenderResult<()>
    {
        for batch in &self.batches
        {
            batch.submit(phase)?;
        }
        Ok(())
    }
}

pub struct ParticleMask;

impl ParticleMask
{
    pub const POSITION:         u32 = 1 << 0;
    pub const SCALE:            u32 = 1 << 1;
    pub const VELOCITY:         u32 = 1 << 2;
    pub const ACCEL:            u32 = 1 << 3;
    pub const LIFETIME:         u32 = 1 << 4;
    pub const CURR_LIFETIME:    u32 = 1 << 5;
    pub const COLOR:            u32 = 1 << 6;
    pub const ROTATION:         u32 = 1 << 7;
    pub const ANGULAR_VELOCITY: u32 = 1 << 8;
    pub const TRAIL:            u32 = 1 << 9;
}

pub(super) fn sample_uniform(min: f32, max: f32) -> f32
{
    let mut rng = rand::rng();
    rand::distr::Uniform::new_inclusive(min, max)
        .unwrap()
        .sample(&mut rng)
}

#[cfg(test)]
pub(crate) fn test_object() -> RenderObject
{
    use crate::backend::{self, Geometry};
    static CONTEXT: std::sync::OnceLock<backend::context::Context> = std::sync::OnceLock::new();
    let context = CONTEXT.get_or_init(||
        {
            let (device, queue) = wgpu::Device::noop(&Default::default());
            backend::context::from_raw(device, queue)
        });
    let shader = backend::shader::from_wgsl(context, None,
        "@vertex fn vs_main(@builtin(vertex_index) i:u32)->@builtin(position) vec4f { return vec4f(f32(i),0.,0.,1.); } @fragment fn fs_main()->@location(0) vec4f { return vec4f(1.); }")
        .unwrap();
    let pipeline = backend::pipeline::create_render(context,
        backend::PipelineDescriptor::fullscreen("particle tests", shader, wgpu::TextureFormat::Rgba8Unorm))
        .unwrap();
    let material = backend::material::create(pipeline, vec![]).unwrap();
    RenderObject::new(std::sync::Arc::new(Geometry::generated(0..3)), material)
}

#[cfg(test)]
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct TestParticle {
    pub color: [f32; 4], pub offset: [f32; 2], pub scale: [f32; 2],
    pub rotation: f32, pub layer: u32, pub depth: f32,
}
#[cfg(test)]
impl Instance for TestParticle
{
}
#[cfg(test)]
impl GpuInstance for TestParticle
{
    fn binding() -> crate::backend::InstanceBinding
    {
        crate::backend::InstanceBinding::Storage
        {
            group:   0,
            binding: 0
        }
    }
}
#[cfg(test)]
pub(crate) fn test_encode(sample: ParticleSample) -> TestParticle
{
    TestParticle
    {
        color:    sample.color,
        offset:   sample.position,
        scale:    sample.scale,
        rotation: sample.rotation,
        layer:    sample.layer,
        depth:    0.0,
    }
}
