// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Simulation CPU de particules et préparation des instances de rendu.
//!
//! Construire une [`EffectDescription`], puis conserver le propriétaire retourné
//! par [`spawn_effect`]. Appeler [`update_effects`] avec un temps en secondes, puis
//! [`prepare_registered_effects`] avant le dessin. La préparation ne dessine pas.
//! Le stockage global ne suit pas l’activation des scènes.
//!
//! Les types [`Access`] et [`ParticleView`] permettent d’implémenter des modules
//! d’initialisation et de simulation depuis une application externe.

mod data;
mod effect;
mod emitter;
pub mod modules;
mod storage;

pub use effect::{EffectDescription, EffectInstance};
pub use emitter::EmitterSettings;
pub use storage::for_each_prepared_effect;
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use storage::{prepare_registered_effects, remove_effect, spawn_effect, update_effects};
pub use storage::{pause_effect, resume_effect};
pub use data::{Access, ParticleData, ParticleView};
