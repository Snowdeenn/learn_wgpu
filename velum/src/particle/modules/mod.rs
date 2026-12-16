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

use crate::backend::instances::Instance;
use crate::particle::data::ParticleView;
use std::sync::Arc;
use rand::distr::Distribution;

use crate::backend::{Geometry, InstanceSource, InstanceBinding};
use crate::backend::{RenderInstance, Sprite, SpriteInstance};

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
    fn init(&self, view: ParticleView<'_>);
}

pub trait UpdateModule: Send + Sync
{
    fn read_mask(&self) -> u32;
    fn write_mask(&self) -> u32;
    fn update(&self, view: ParticleView<'_>, dt: f32);
}

pub trait RenderModule: Send + Sync
{
    /// Number of positions retained per particle by the effect, including its head.

    fn trail_capacity(&self) -> usize
    {
        0
    }
    fn read_mask(&self) -> u32;
    fn prepare(&self, view: ParticleView<'_>, output: &mut RenderModuleOutput);
}

/// Attach persistent mesh/texture owners without changing historical module structs.
pub struct RetainedRenderModule<M, H: crate::ResourceHandle>
{
    module: M,
    _owner: crate::SharedResource<H>,
}
pub trait RenderModuleExt: RenderModule + Sized
{
    fn with_resource<H: crate::ResourceHandle + Send + Sync>(
        self,
        owner: crate::SharedResource<H>,
    ) -> RetainedRenderModule<Self, H>
    {
        RetainedRenderModule
        {
            module: self,
            _owner: owner,
        }
    }
}
impl<M: RenderModule> RenderModuleExt for M
{
}
impl<M: RenderModule, H: crate::ResourceHandle + Send + Sync> RenderModule
    for RetainedRenderModule<M, H>
{
    fn trail_capacity(&self) -> usize
    {
        self.module.trail_capacity()
    }
    fn read_mask(&self) -> u32
    {
        self.module.read_mask()
    }
    fn prepare(&self, view: ParticleView<'_>, output: &mut RenderModuleOutput)
    {
        self.module.prepare(view, output);
    }
}

pub struct ParticleSpriteInstance
{
    pub render: RenderInstance,
    pub sprite: Sprite,
}

impl Instance for ParticleSpriteInstance
{
}

impl SpriteInstance for ParticleSpriteInstance
{
    fn render_instance(&self) -> RenderInstance
    {
        self.render
    }

    fn sprite(&self) -> &Sprite
    {
        &self.sprite
    }

    fn sprite_mut(&mut self) -> &mut Sprite
    {
        &mut self.sprite
    }
}

pub struct ParticleGeometryInstance {
    pub geometry: Arc<Geometry>,
    pub render: RenderInstance,
}
impl Instance for ParticleGeometryInstance {}
impl InstanceSource for ParticleGeometryInstance {
    type Gpu = RenderInstance;
    fn gpu_data(&self) -> Self::Gpu { self.render }
    fn binding() -> InstanceBinding { crate::backend::standard::Slots::default().instance_binding() }
}

#[derive(Default)]
pub struct RenderModuleOutput
{
    sprite: Vec<ParticleSpriteInstance>,
    geometry: Vec<ParticleGeometryInstance>,
}

impl RenderModuleOutput
{
    pub fn sprites(&self) -> &[ParticleSpriteInstance]
    {
        &self.sprite
    }
    pub fn geometries(&self) -> &[ParticleGeometryInstance]
    {
        &self.geometry
    }
    pub fn clear(&mut self)
    {
        self.geometry.clear();
        self.sprite.clear();
    }

    pub fn sprite(&mut self) -> &mut [ParticleSpriteInstance]
    {
        &mut self.sprite
    }

    pub fn geometry(&mut self) -> &mut [ParticleGeometryInstance]
    {
        &mut self.geometry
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
