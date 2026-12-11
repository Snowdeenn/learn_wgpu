// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Caméra et contrôleur 2D.
//!
//! La caméra construit les transformations ; l’hôte actualise sa résolution et
//! son état lors des événements. Le contrôleur est un utilitaire optionnel :
//! Velum ne prend pas possession de la boucle d’événements.

mod d2;
mod d3;

pub use d2::*;
pub use d3::*;
