// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Shared resource registries for applications embedding Velum.
//!
//! These are the backend's own modules: registration through this API and
//! rendering through the backend use the same global storages. Registries are
//! shared by all scenes and all `Velum` instances in this process.
//! The `buffer`, `texture`, `target` and `text` reexports provide owned resources without global registries.
//!
//! Render targets are autonomous shared owners created with an explicit context.
//!
//! ```no_run
//! use velum::registries::{context::Context, target};
//!
//! fn create(context: &Context, descriptor: target::RenderTargetDescriptor)
//!     -> velum::backend::RenderResult<target::RenderTarget>
//! {
//!     target::create_target(context, &descriptor)
//! }
//! ```

pub use crate::backend::pipeline;
pub use crate::backend::pipeline::compute;
pub use crate::backend::{bindings, buffer, context, geometry, material, sampler, shape, target, text, texture};
pub use crate::particle;
