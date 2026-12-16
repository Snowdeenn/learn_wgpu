// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Compatibility reexports for applications embedding Velum.
//!
//! GPU resources and particle effects own their dependencies directly; they do
//! not use a shared global resource registry. The legacy `context` helpers still
//! provide access to the default context and registered GPU connections.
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
pub use crate::backend::{bindings, buffer, context, geometry, material, sampler, target, text, texture};
pub use crate::particle;
