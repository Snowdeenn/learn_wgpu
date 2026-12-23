// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Bibliothèque de rendu et d’orchestration de scènes pour applications Rust.
//!
//! # Choisir un point d’entrée
//!
//! - [`Velum`], [`Scene`] et [`RenderData`] : sélection et données des scènes.
//! - [`SceneRenderer`] : planning explicite des passes et connexions d’effets.
//! - [`backend::renderer`] : fenêtre, acquisition et soumission des frames.
//! - [`backend::object`] : objets, matériaux et phases de dessin.
//! - [`effects`] : post-traitement ; [`particle`] : simulation CPU de particules.
//! - [`geometry`] : primitives CPU ; [`camera`] : transformations 2D.
//!
//! # Cycle d’intégration
//!
//! L’hôte possède la boucle d’événements. Il crée le renderer une seule fois,
//! conserve ses ressources, actualise la simulation, prépare les données de
//! dessin, acquiert une frame et encode la scène. Appeler `finish` uniquement
//! après un encodage réussi ; abandonner la frame après une erreur.
//!
//! Un identifiant ne garde pas une ressource vivante : conserver son
//! [`OwnedResource`] ou ses [`SharedResource`] pendant son utilisation.
//! Désactiver une scène ne suspend pas les simulations globales de particules.
//!
//! # Exemples
//!
//! Depuis le dépôt : `cargo run -p velum --example minimal_window` ouvre une
//! fenêtre sans assets. `cargo run -p velum --example offscreen --features standard -- image.png`
//! produit un rendu sans fenêtre. Les guides détaillés se trouvent dans `doc/`
//! à la racine du dépôt. L’API de cette version expérimentale peut évoluer.
//!
//! # Scène et données sans initialisation GPU
//!
//! ```
//! use velum::{scene_renderer, RenderData, Scene, Velum};
//!
//! let mut data = RenderData::new();
//! let position = data.insert([0.0_f32, 0.0]);
//! let renderer = scene_renderer::renderer().build();
//! let mut velum = Velum::new();
//! let world = velum.add_scene(Scene { renderer, data });
//! velum.activate(world)?;
//! velum.scene_mut(world).unwrap().data.require_mut(position)?[0] = 10.0;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
pub mod api;
pub mod backend;
pub mod camera;
pub mod core;
pub mod effects;
pub mod geometry;
pub mod particle;
pub mod collections;
pub mod profiling;

pub use api::scene::{RenderData, RenderDataError, RenderDataId, Scene, SceneId};
pub use api::scene_renderer::{EffectId, EffectSource, ScheduleAnchor, ScheduleError, SceneRenderer, SceneRendererBuilder};
pub use api::{SceneError, Velum, scene, scene_renderer};

pub use collections::{memory, validation, ScratchBuffer};

/// Optional ready-made shaders and GPU payloads built on the public backend.
#[cfg(feature = "standard")]
pub mod standard;
