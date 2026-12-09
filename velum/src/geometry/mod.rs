// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Géométries CPU, primitives et tessellation.
//!
//! Les types et fonctions sont réexportés directement dans ce module : importer
//! `velum::geometry::Mesh`, sans passer par le module interne `mesh`. Ces données
//! sont distinctes des géométries GPU de [`crate::backend::geometry`].

mod mesh;
mod primitives;
mod shape;
mod tessellator;

pub use shape::{NinePatchMargins, Shape, UvRect};
pub use tessellator::Tesselator;
pub use primitives::*;
pub use mesh::*;
