// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Ancien conteneur de données de frame.
//!
//! Pour une nouvelle intégration des opérations de rendu, utiliser
//! [`crate::RenderData`]. Ce module reste accessible pour les usages historiques.

use super::{instances::InstanceStorage, text::Text};

/// Persistent CPU instances. GPU resources stay in their dedicated storages.
#[derive(Default)]
pub struct FrameData
{
    pub instances: InstanceStorage,
    pub text:      Vec<Text>,
}

impl FrameData
{
    pub fn new() -> Self
    {
        Self::default()
    }
}
