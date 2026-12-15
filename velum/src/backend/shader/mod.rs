// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

mod api;
mod handle;
mod source;
mod analysis;
mod error;
mod reflection;

pub use api::{create, from_file, from_wgsl};
pub use handle::Shader;
pub use error::ShaderError;
pub use wgpu::naga;
pub use reflection::*;
