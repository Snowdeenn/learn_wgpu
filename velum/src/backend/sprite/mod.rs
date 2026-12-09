// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Sprites, instances et regroupement des commandes de dessin.
//!
//! Les helpers dessinent avec un pipeline compatible déjà lié dans la passe.
//! Une instance référence sa texture sans en posséder la durée de vie. Conserver
//! le propriétaire de la texture dans les données de l’application ou de la scène.

mod batch;
mod draw;
mod instance;

pub use batch::*;
pub use draw::*;
pub use instance::*;
