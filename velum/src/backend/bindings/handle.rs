// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::sync::{Arc, RwLock};

use crate::backend::{context::Context, RenderResult};
use super::{BindingResource, validation::validate_set};

/// A shared owner of binding resources, independent of any registry.
#[derive(Clone)]
pub struct BindingSet
{
    inner: Arc<BindingSetInner>,
}
struct BindingSetInner
{
    context: Context,
    group:   u32,
    entries: RwLock<Vec<(u32, BindingResource)>>,
}
impl PartialEq for BindingSet
{
    fn eq(&self, other: &Self) -> bool
    {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}
impl Eq for BindingSet
{
}
impl BindingSet
{
    pub fn context(&self) -> &Context
    {
        &self.inner.context
    }
    pub fn group(&self) -> u32
    {
        self.inner.group
    }
    /// A consistent snapshot; no resource lock is held during GPU work.

    pub fn entries(&self) -> Vec<(u32, BindingResource)>
    {
        self.inner.entries.read().unwrap().clone()
    }
    pub fn same_set(&self, other: &Self) -> bool
    {
        self == other
    }
    /// Validates before publishing. Existing clones observe the replacement.

    pub fn replace_entries(&self, entries: Vec<(u32, BindingResource)>) -> RenderResult<()>
    {
        let validated = create(self.context(), self.group(), entries)?;
        *self.inner.entries.write().unwrap() = validated.entries();
        Ok(())
    }
}

pub fn create(context: &Context, group: u32, entries: Vec<(u32, BindingResource)>) -> RenderResult<BindingSet>
{
    let set = BindingSet
    {
        inner: Arc::new(BindingSetInner
            {
                context: context.clone(),
                group,
                entries: RwLock::new(entries),
            })
    };
    validate_set(&set)?;
    Ok(set)
}
