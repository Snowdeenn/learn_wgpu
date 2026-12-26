// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use new_collection::{Arena, Id};

use crate::{api::scene::RenderData, backend::encoder::CommandEncoder};

use super::{PassContext, PassError, execution};

/// A persistent, explicitly ordered list. No dependency graph or implicit passes.
pub struct PassList
{
    passes: Arena<PassContext>,
    order:  Vec<Id<PassContext>>,
}

pub fn execute(
    passes: &mut PassList,
    encoder: &mut CommandEncoder,
    surface_view: &wgpu::TextureView,
    data: &mut RenderData,
) -> Result<(), PassError>
{
    for &id in &passes.order
    {
        execution::execute_one(&mut passes.passes[id], encoder, surface_view, data)?;
    }
    Ok(())
}

impl PassList
{
    pub fn ids(&self) -> &[Id<PassContext>]
    {
        &self.order
    }
    pub fn get(&self, id: Id<PassContext>) -> Option<&PassContext>
    {
        self.passes.get(id)
    }
    pub fn new() -> Self
    {
        PassList
        {
            passes: Arena::new(),
            order:  Vec::new(),
        }
    }

    #[inline]
    pub fn insert(&mut self, pass: PassContext) -> Id<PassContext>
    {
        let id = self.passes.insert(pass);
        self.order.push(id);

        id
    }

    #[inline]
    pub fn get_mut(&mut self, id: Id<PassContext>) -> Option<&mut PassContext>
    {
        self.passes.get_mut(id)
    }
}
