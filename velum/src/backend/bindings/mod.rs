// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Schémas de bindings et résolution des ressources de matériaux.
//!
//! Un schéma décrit les groupes attendus par le shader. Les ensembles fournissent
//! les ressources concrètes ; respecter le contexte et les usages déclarés.

mod builder;
mod handle;
mod layout;
mod presets;
mod resolution;
mod resource;
mod schema;
mod usage;
mod validation;

pub use handle::{create, BindingSet};
pub use layout::ResolvedLayouts;
pub use presets::{array_entry, buffer_entry, sampled_texture_group};
pub use resolution::{resolve_group, ResolvedGroup};
pub use resource::BindingResource;
pub use schema::{BindingEntry, BindingSchema, GroupSchema};
pub use usage::BindingUse;

pub(crate) use resolution::resolve;
#[allow(unused_imports)]
pub(crate) use validation::{validate_contributions, validate_resource};

#[cfg(test)]
mod tests;
