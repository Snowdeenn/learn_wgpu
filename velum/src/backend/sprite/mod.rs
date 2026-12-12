// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Sprites, instances et regroupement des commandes de dessin.
//!
//! Les helpers dessinent avec un pipeline compatible déjà lié dans la passe.
//! Les instances conservent leurs textures propriétaires. Les binding sets et
//! schémas de groupes assemblent les vues et samplers lors de la préparation.

mod batch;
mod draw;
mod instance;

pub use batch::*;
pub use draw::*;
pub use instance::*;
