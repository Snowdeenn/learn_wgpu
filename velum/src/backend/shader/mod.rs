// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

mod api;
mod handle;

pub use api::{create, from_file, from_wgsl};
pub use handle::Shader;
