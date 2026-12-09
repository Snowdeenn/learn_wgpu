// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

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
