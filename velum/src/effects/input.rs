//! Description des entrées d’effets et de leurs contraintes.
//!
//! Les connexions sont résolues et validées par le gestionnaire de scène
//! avant l’exécution des passes.

// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

/// Texture category expected by an effect input.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectInputKind
{
    Color,
    Depth,
}

/// Describes an input; the connected target remains owned by its creator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectInputDesc
{
    pub name:     &'static str,
    pub required: bool,
    pub kind:     EffectInputKind,
}
