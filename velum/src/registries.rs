// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Shared resource registries for applications embedding Velum.
//!
//! These are the backend's own modules: registration through this API and
//! rendering through the backend use the same global storages. Registries are
//! shared by all scenes and all `Velum` instances in this process.
//! The `buffer` and `texture` reexports provide owned resources without global registries.
//!
//! Initialize [`context::init`] before creating GPU resources. Keep the returned
//! [`crate::OwnedResource`] (or a shared owner) alive while its ID is in use.
//! Dropping an owner removes its entry; copying an ID does not retain it.
//!
//! ```no_run
//! use velum::registries::{context, target};
//!
//! fn initialize(adapter: &wgpu::Adapter, descriptor: target::RenderTargetDescriptor)
//!     -> Result<velum::OwnedResource<target::RenderTargetId>, context::InitError>
//! {
//!     context::init_with_adapter(adapter)?;
//!     let owner = target::register(None, descriptor);
//!     let target = target::get(owner.id()).expect("registered target");
//!     Ok(owner)
//! }
//! ```

pub use crate::backend::pipeline;
pub use crate::backend::pipeline::compute;
pub use crate::backend::{
    binding_set, bindings, buffer, context, geometry, material, sampler, shape, target, text, texture,
};
pub use crate::particle;
