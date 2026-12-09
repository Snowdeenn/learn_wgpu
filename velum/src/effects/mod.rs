// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Effets de rendu raccordables aux scènes.
//!
//! [`RenderEffect`] expose les entrées, la sortie et les passes d’un effet.
//! Le `SceneRenderer` gère les connexions et leur validation. Flou, composition
//! et présentation sont disponibles ; bloom et HDR sont des emplacements réservés.
//! Les effets de particules appartiennent à [`crate::particle`].

pub mod bloom;
pub mod blur;
pub mod composite;
pub mod effect;
pub mod error;
pub mod hdr;
pub mod input;
pub mod present;

pub use effect::RenderEffect;
pub use error::EffectError;
pub use input::{EffectInputDesc, EffectInputKind};

pub use bloom::*;
pub use blur::{BlurEffect, BlurHorizontalOperation, BlurParams, BlurSettings, BlurVerticalOperation};
pub use composite::*;
pub use hdr::*;
pub use present::*;
