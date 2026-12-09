// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::core::OwnedResource;
use crate::core::ResourceHandle;
use std::sync::{Mutex, OnceLock};

use new_collection::{Arena, Id};

use super::{BindingSetError, TextureBinding, TextureBindingSet};

pub type TextureBindingSetId = Id<TextureBindingSet>;

impl ResourceHandle for TextureBindingSetId
{
    fn release(self)
    {
        remove(self);
    }
}
static STORAGE: OnceLock<Mutex<Arena<TextureBindingSet>>> = OnceLock::new();

fn storage() -> &'static Mutex<Arena<TextureBindingSet>>
{
    STORAGE.get_or_init(|| Mutex::new(Arena::new()))
}

pub fn register(
    context_id: Option<super::context::ContextId>,
    layout: &wgpu::BindGroupLayout,
    entries: Vec<TextureBinding>,
) -> Result<OwnedResource<TextureBindingSetId>, BindingSetError>
{
    let set = TextureBindingSet::new(context_id, layout.clone(), entries)?;
    Ok(OwnedResource::new(storage().lock().unwrap().insert(set)))
}

/// Resolve immediately before binding. A resize refreshes only the sets being used.
/// Samplers are owned immutable handles, so they need no revision tracking.
pub fn group(id: TextureBindingSetId) -> Result<wgpu::BindGroup, BindingSetError>
{
    let mut sets = storage().lock().unwrap();
    let set      = sets.get_mut(id).ok_or(BindingSetError::MissingSet(id))?;
    set.refresh()?;
    Ok(set.group.clone())
}

/// Reconnects an existing set while preserving the ID referenced by operations.
pub fn update(id: TextureBindingSetId, entries: Vec<TextureBinding>) -> Result<(), BindingSetError>
{
    let mut sets = storage().lock().unwrap();
    let set      = sets.get_mut(id).ok_or(BindingSetError::MissingSet(id))?;
    *set = TextureBindingSet::new(set.context_id, set.layout.clone(), entries)?;
    Ok(())
}

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub fn remove(id: TextureBindingSetId) -> bool
{
    let mut sets = storage().lock().unwrap();
    if sets.get(id).is_none()
    {
        return false;
    }
    sets.remove(id).is_some()
}
