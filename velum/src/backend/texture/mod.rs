// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Owned GPU textures, views, image arrays and named atlases.
mod resource;
mod builder;
mod error;
mod options;
mod loading;
mod array;
mod atlas;
mod asset;
pub use resource::*;
pub use builder::*;
pub use error::*;
pub use options::*;
pub use loading::*;
pub use array::*;
pub use atlas::*;
pub use asset::*;

#[cfg(test)]
mod tests;
