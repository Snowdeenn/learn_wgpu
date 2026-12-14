// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::BindingSet;

#[derive(Clone)]
pub struct BindingUse
{
    pub set: BindingSet,
    /// Dynamic offsets in increasing binding order within this set.

    pub dynamic_offsets: Vec<u32>,
    /// Explicit object substitutions. Ordinary contributions reject collisions.

    pub replace: bool,
}
impl From<BindingSet> for BindingUse
{
    fn from(set: BindingSet) -> Self
    {
        Self
        {
            set,
            dynamic_offsets: vec![],
            replace:         false,
        }
    }
}
impl BindingUse
{
    pub fn overriding(set: BindingSet) -> Self
    {
        Self
        {
            replace: true,
            ..set.into()
        }
    }
    pub fn with_offsets(mut self, offsets: Vec<u32>) -> Self
    {
        self.dynamic_offsets = offsets;
        self
    }
}
