// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Optional rendering modules grouped by dimension.

pub mod d2;
pub mod d3;

// Preserve the original 2D API.
pub use d2::{Cameras, Slots, mesh, sprite, sprite_array};
