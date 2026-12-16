// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Propriété des ressources et utilitaires applicatifs.
//!
//! [`OwnedResource`] retire une ressource à sa destruction. `share()` transfère
//! sa propriété vers des [`SharedResource`] ; le dernier clone la libère. Un ID
//! copié ne prolonge pas cette durée de vie. Le retrait explicite peut invalider
//! un ID même si un propriétaire existe encore.

mod input;

pub use input::*;
mod resources;
pub use resources::{OwnedResource, ResourceHandle, Resources, SharedResource};

pub fn next_id() -> u64
{
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}
