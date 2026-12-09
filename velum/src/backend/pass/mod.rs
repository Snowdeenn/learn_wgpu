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

use crate::api::scene::RenderDataError;
use crate::backend::RenderError;
use crate::effects::EffectError;
mod builder;
mod list;
mod macros;
pub mod operation;
#[cfg(test)]
mod tests;

pub use crate::backend::target::PassTarget;
pub use builder::*;
pub use list::{PassList, execute, execute_one};
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use operation::{ComputeOperation, RenderOperation, RenderSequence};

use crate::backend::{binding_set::BindingSetError, target::RenderTargetId, text::TextError};

pub enum PassContext
{
    Render
    {
        label:     Option<&'static str>,
        target:    PassTarget,
        load:      wgpu::LoadOp<wgpu::Color>,
        store:     wgpu::StoreOp,
        depth:     Option<RenderTargetId>,
        operation: Box<dyn RenderOperation>,
        active:    bool,
    },
    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    Compute
    {
        label:     Option<&'static str>,
        operation: Box<dyn ComputeOperation>,
        active:    bool,
    },
}

pub fn render(
    label: Option<&'static str>,
    target: impl Into<PassTarget>,
    load: wgpu::LoadOp<wgpu::Color>,
    operation: impl RenderOperation + 'static,
    active: bool,
) -> PassContext
{
    PassContext::Render
    {
        label,
        target: target.into(),
        load,
        store:     wgpu::StoreOp::Store,
        depth:     None,
        operation: Box::new(operation),
        active,
    }
}

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub fn compute(label: Option<&'static str>, operation: impl ComputeOperation + 'static, active: bool,) -> PassContext
{
    PassContext::Compute
    {
        label,
        operation: Box::new(operation),
        active,
    }
}

#[derive(Debug)]
pub enum PassError
{
    Schedule(crate::api::scene_renderer::ScheduleError),
    Effect(EffectError),
    Draw(RenderError),
    Instances(crate::backend::instances::InstanceError),
    InvalidDepthTarget(RenderTargetId),
    MissingTarget(RenderTargetId),
    InvalidColorTarget(RenderTargetId),
    MissingPipeline,
    MissingInstances,
    MissingData,
    Data(RenderDataError),
    BindingSet(BindingSetError),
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
            Self::Instances(error)       => error.fmt(f),
            Self::InvalidDepthTarget(id) => write!(f, "Invalid or mismatched depth target: {id}"),
            Self::MissingTarget(id)      => write!(f, "Unknown pass target: {id}"),
            Self::InvalidColorTarget(id) =>
            {
                write!(f, "Target is not a color render attachment: {id}")
            }
            Self::MissingPipeline   => f.write_str("Unknown operation pipeline"),
            Self::MissingInstances  => f.write_str("Unknown operation instances"),
            Self::MissingData       => f.write_str("Missing operation data"),
            Self::Data(error)       => error.fmt(f),
            Self::BindingSet(error) => error.fmt(f),
            Self::Text(error)       => error.fmt(f),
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
            Self::Schedule(error)   => Some(error),
            Self::Effect(error)     => Some(error),
            Self::Draw(error)       => Some(error),
            Self::Instances(error)  => Some(error),
            Self::Data(error)       => Some(error),
            Self::BindingSet(error) => Some(error),
            Self::Text(error)       => Some(error),
            _                       => None,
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

impl From<BindingSetError> for PassError
{
    fn from(error: BindingSetError) -> Self
    {
        Self::BindingSet(error)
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
    pub fn with_depth(mut self, target: RenderTargetId) -> Self
    {
        if let Self::Render { depth, .. } = &mut self
        {
            *depth = Some(target);
        }
        self
    }
}

impl From<crate::backend::instances::InstanceError> for PassError
{
    fn from(error: crate::backend::instances::InstanceError) -> Self
    {
        Self::Instances(error)
    }
}
