// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Simulation CPU de particules et préparation des instances de rendu.
//!
//! Construire une [`EffectDescription`], puis conserver un [`ParticleEffect`].
//! Un [`ParticleSystem`] regroupe des références faibles pour les traitements
//! collectifs. L'application appelle simulation et préparation avant le dessin.
//!
//! Les modules reçoivent les données des particules.

mod data;
mod type_data;
mod effect;
mod emitter;
pub mod modules;
mod handle;
mod system;

pub use effect::{EffectDescription, EffectInstance};
pub use emitter::EmitterSettings;
pub use handle::*;
pub use system::*;
pub use data::{ParticleData};
