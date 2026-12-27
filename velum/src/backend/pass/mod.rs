// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Passes render/compute et opérations applicatives.
//!
//! Une opération encode des commandes ; une liste détermine leur ordre et leurs
//! attachments. Les données persistantes viennent de [`crate::RenderData`].
//! Exécuter une liste une seule fois par chemin de rendu ; la soumission appartient
//! à la frame ou à l’hôte qui possède l’encodeur.

pub use attachement::{ColorAttachement, DepthAttachement, RenderAttachement};
use crate::{api::scene::RenderDataError, backend::FrameRetention};
use crate::backend::RenderError;
use crate::effects::EffectError;
mod builder;
mod list;
mod macros;
pub(crate) mod attachement;
pub mod execution;
pub mod operation;
#[cfg(test)]
mod tests;

pub use crate::backend::target::PassTarget;
pub use builder::*;
pub use execution::execute_one;
pub use list::{PassList, execute};
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use operation::{ComputeOperation, RenderOperation, RenderSequence};

use crate::backend::{target::RenderTarget, text::TextError};

pub struct RenderPass<'a>
{
    #[cfg(feature = "profiling-gpu")]
    pub(crate) profiling: crate::profiling::gpu::PassRecording<'a>,
    pub(crate) raw:       wgpu::RenderPass<'a>,
    #[cfg(feature="profiling-metrics")]
    pub(crate) metric_context: Option<crate::profiling::ProfilingContext>,
    pub(crate) retention:      &'a mut FrameRetention,
}

impl<'a> RenderPass<'a>
{
    /// Accounts direct commands here so objects and effects share the same producer.

    pub fn draw(&mut self, vertices: std::ops::Range<u32>, instances: std::ops::Range<u32>)
    {
        let count = instances.len() as u64;
        self.raw.draw(vertices, instances);
        #[cfg(feature="profiling-metrics")]
        let _guard = crate::profiling::enter_optional_context(self.metric_context);
        super::report::record_draw(count);
    }

    pub fn draw_indexed(&mut self, indices: std::ops::Range<u32>, base_vertex: i32, instances: std::ops::Range<u32>)
    {
        let count = instances.len() as u64;
        self.raw.draw_indexed(indices, base_vertex, instances);
        #[cfg(feature="profiling-metrics")]
        let _guard = crate::profiling::enter_optional_context(self.metric_context);
        super::report::record_draw(count);
    }

    pub fn into_raw(self) -> wgpu::RenderPass<'a>
    {
        self.raw
    }
    pub fn retain<T: Send + Sync + 'static>(&mut self, resource: T)
    {
        self.retention.retain(resource);
    }

    pub fn raw_mut(&mut self) -> &mut wgpu::RenderPass<'a>
    {
        &mut self.raw
    }
}

impl<'a> Deref for RenderPass<'a>
{
    type Target = wgpu::RenderPass<'a>;

    fn deref(&self) -> &Self::Target
    {
        &self.raw
    }
}

impl DerefMut for RenderPass<'_>
{
    fn deref_mut(&mut self) -> &mut Self::Target
    {
        &mut self.raw
    }
}

pub struct ComputePass<'a>
{
    #[cfg(feature = "profiling-gpu")]
    pub(crate) profiling: crate::profiling::gpu::PassRecording<'a>,
    pub(crate) raw:       wgpu::ComputePass<'a>,
    #[cfg(feature="profiling-metrics")]
    pub(crate) metric_context: Option<crate::profiling::ProfilingContext>,
    pub(crate) retention:      &'a mut FrameRetention,
}

impl ComputePass<'_>
{
    pub fn dispatch_workgroups(&mut self, x: u32, y: u32, z: u32)
    {
        self.raw.dispatch_workgroups(x, y, z);
        #[cfg(feature="profiling-metrics")]
        let _guard = crate::profiling::enter_optional_context(self.metric_context);
        super::report::record_dispatch();
    }
    pub fn retain<T: Send + Sync + 'static>(&mut self, resource: T)
    {
        self.retention.retain(resource);
    }
}

use std::ops::{Deref, DerefMut};

impl<'a> Deref for ComputePass<'a>
{
    type Target = wgpu::ComputePass<'a>;

    fn deref(&self) -> &Self::Target
    {
        &self.raw
    }
}

impl<'a> DerefMut for ComputePass<'a>
{
    fn deref_mut(&mut self) -> &mut Self::Target
    {
        &mut self.raw
    }
}

pub enum PassContext<
    T = RenderTarget,
    R = Box<dyn RenderOperation>,
    C = Box<dyn ComputeOperation>,
>
{
    Render
    {
        label:       Option<&'static str>,
        attachement: RenderAttachement<T>,
        operation:   R,
    },

    Compute
    {
        label:     Option<&'static str>,
        operation: C,
    },
}

use crate::backend::graph::ResourceId;
use crate::backend::graph::GraphOperation;
pub type GraphPassContext = PassContext<
    ResourceId,
    GraphOperation<dyn RenderOperation>,
    GraphOperation<dyn ComputeOperation>,
>;

pub type CompiledPassContext = PassContext<ResourceId>;

pub fn render(
    label: Option<&'static str>,
    target: impl Into<PassTarget>,
    load: wgpu::LoadOp<wgpu::Color>,
    operation: impl RenderOperation + 'static,
) -> PassContext
{
    PassContext::Render
    {
        label,
        attachement: RenderAttachement
        {
            colors: vec![Some(ColorAttachement
            {
                target: target.into(),
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })],
            depth: None,
        },
        operation: Box::new(operation),
    }
}

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub fn compute(label: Option<&'static str>, operation: impl ComputeOperation + 'static,) -> PassContext
{
    PassContext::Compute
    {
        label,
        operation: Box::new(operation),
    }
}

#[derive(Debug)]
pub enum PassError
{
    Schedule(crate::api::scene_renderer::ScheduleError),
    Effect(EffectError),
    Draw(RenderError),
    InvalidDepthTarget(RenderTarget),
    InvalidColorTarget(RenderTarget),
    MissingPipeline,
    MissingInstances,
    MissingData,
    Data(RenderDataError),
    Text(TextError),
}

impl std::fmt::Display for PassError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::Schedule(error)        => error.fmt(f),
            Self::Effect(error)          => error.fmt(f),
            Self::Draw(error)            => error.fmt(f),
            Self::InvalidDepthTarget(id) => write!(f, "Invalid or mismatched depth target: {id:?}"),
            Self::InvalidColorTarget(id) =>
            {
                write!(f, "Target is not a color render attachment: {id:?}")
            }
            Self::MissingPipeline  => f.write_str("Unknown operation pipeline"),
            Self::MissingInstances => f.write_str("Unknown operation instances"),
            Self::MissingData      => f.write_str("Missing operation data"),
            Self::Data(error)      => error.fmt(f),
            Self::Text(error)      => error.fmt(f),
        }
    }
}

impl From<RenderDataError> for PassError
{
    fn from(error: RenderDataError) -> Self
    {
        Self::Data(error)
    }
}

impl std::error::Error for PassError
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)>
    {
        match self
        {
            Self::Schedule(error) => Some(error),
            Self::Effect(error)   => Some(error),
            Self::Draw(error)     => Some(error),
            Self::Data(error)     => Some(error),
            Self::Text(error)     => Some(error),
            _                     => None,
        }
    }
}

impl From<EffectError> for PassError
{
    fn from(error: EffectError) -> Self
    {
        Self::Effect(error)
    }
}

impl From<crate::backend::RenderError> for PassError
{
    fn from(error: crate::backend::RenderError) -> Self
    {
        Self::Draw(error)
    }
}


impl From<TextError> for PassError
{
    fn from(error: TextError) -> Self
    {
        Self::Text(error)
    }
}

impl PassContext
{
    pub fn with_depth(mut self, target: impl Into<RenderTarget>) -> Self
    {
        if let Self::Render { attachement, .. } = &mut self
        {
            attachement.depth = Some(DepthAttachement
                {
                    target: target.into(),
                    ops: wgpu::Operations
                    {
                        load:  wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    },
                });
        }
        self
    }
}
