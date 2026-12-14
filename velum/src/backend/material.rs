// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Matériaux associant un contexte de pipeline et ses bindings.
//!
//! Les objets de rendu utilisent un matériau pour résoudre leur pipeline
//! et leurs ressources. Conserver les propriétaires des ressources référencées.

use super::{
    BindingSet, RenderError, RenderResult,
    pipeline::RenderPipeline,
    storage::{self, ResourceId},
};
use crate::backend::context::ContextId;
use crate::OwnedResource;

#[derive(Clone)]
pub struct Material
{
    pub context: RenderPipeline,
    /// Parameters are persistent uniform bindings, created with `BindingResource::uniform`.

    pub bindings: Vec<BindingSet>,
}
pub type MaterialId = ResourceId<Material>;
storage::stored!(Material);
pub use storage::{get, remove};

pub fn try_register(material: Material) -> RenderResult<OwnedResource<MaterialId>>
{
    validate(&material)?;
    Ok(storage::insert(material))
}
/// Registers a material after checking the GPU context of its pipeline.
pub fn try_register_in(material: Material, context_id: Option<ContextId>,) -> RenderResult<OwnedResource<MaterialId>>
{
    validate_in(&material, Some(context_id))?;
    Ok(storage::insert(material))
}
pub fn try_update(id: MaterialId, material: Material) -> RenderResult<()>
{
    validate(&material)?;
    if !storage::replace(id, material)
    {
        return Err(RenderError::new("material", "missing resource"));
    }
    Ok(())
}
fn validate(material: &Material) -> RenderResult<()>
{
    validate_in(material, None)
}
fn validate_in(material: &Material, context_id: Option<Option<ContextId>>) -> RenderResult<()>
{
    let context = &material.context;
    if let Some(id) = context_id
    {
        if !context.context().same_device(super::gpu(id)?.as_ref())
        {
            return Err(RenderError::new("material", "GPU context mismatch"));
        }
    }
    super::bindings::validate_contributions(
        context.context(),
        context.layouts(),
        &material.bindings,
    )
}
