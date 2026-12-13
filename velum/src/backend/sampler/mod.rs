// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Construction des samplers GPU.
//!
//! Choisir les filtres selon la texture et le shader ; les helpers `filtering`
//! et `pixel_art` proposent deux points de départ. Le sampler doit appartenir
//! au même contexte que les ressources de la passe.

#![allow(unused)]

mod builder;
mod error;
mod kind;
mod presets;
mod resource;

pub use builder::SamplerBuilder;
pub use error::SamplerError;
pub use kind::{Comparison, Filtering, NonFiltering, SamplingKind};
pub use presets::*;
pub use resource::Sampler;
