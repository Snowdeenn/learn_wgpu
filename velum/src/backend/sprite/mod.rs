// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Sprites, instances et regroupement des commandes de dessin.
//!
//! Les helpers préparent des objets de rendu à soumettre dans une phase.
//! Les instances conservent leurs textures propriétaires. Les binding sets et
//! schémas de groupes assemblent les vues et samplers lors de la préparation.

mod batch;
mod instance;
mod resolve;
mod prepare;

pub use batch::*;
pub use instance::*;
pub use prepare::{prepare_sprites, prepare_sprite_batch, prepare_sprite_batches};

pub use resolve::{ResolvedSprite, resolve_sprite};
