// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Matériaux associant un contexte de pipeline et ses bindings.
//!
//! Les objets de rendu utilisent un matériau pour résoudre leur pipeline
//! et leurs ressources. Conserver les propriétaires des ressources référencées.

use super::{
    BindingSet, RenderResult,
    pipeline::RenderPipeline,
};
use crate::backend::context::Context;
use std::sync::Arc;

#[derive(Clone)]
pub struct Material
{
    inner: Arc<MaterialInner>,
}

struct MaterialInner
{
    pipeline: RenderPipeline,
    bindings: Vec<BindingSet>,
}

impl Material
{
    pub fn pipeline(&self) -> &RenderPipeline
    {
        &self.inner.pipeline
    }
    pub fn context(&self) -> &Context
    {
        self.inner.pipeline.context()
    }
    pub fn bindings(&self) -> &[BindingSet]
    {
        &self.inner.bindings
    }
    pub fn same_material(&self, other: &Self) -> bool
    {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

pub fn create(pipeline: RenderPipeline, bindings: Vec<BindingSet>,) -> RenderResult<Material>
{
    validate(&pipeline, &bindings)?;

    Ok(Material
        {
            inner: Arc::new(MaterialInner
                {
                    pipeline,
                    bindings
                })
        })
}

pub fn try_update(material: &mut Material, pipeline: RenderPipeline, bindings: Vec<BindingSet>,) -> RenderResult<()>
{
    let replacement = create(pipeline, bindings)?;

    *material = replacement;

    Ok(())
}

fn validate(pipeline: &RenderPipeline, bindings: &[BindingSet],) -> RenderResult<()>
{
    super::bindings::validate_contributions(
        pipeline.context(),
        pipeline.layouts(),
        bindings,
    )
}
