// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Texte Glyphon : ressources, préparation et dessin.
//!
//! Créer un `TextSystem` avec le contexte et le format de destination. Les textes
//! et batches sont des propriétaires clonables, sans registre global. Préparer
//! avant de dessiner ; `Frame` et `OffscreenFrame` clôturent les préparations.
//! Avec un encodeur externe, utiliser `encoder::submit(encoder.finish())`
//! ou abandonner les commandes pour lib?rer les ressources.
//! Comme les autres uploads immédiats du backend, ce cycle suppose une seule
//! frame en cours par thread ; ne pas entrelacer préparation et clôture de frames.
//!
//! ```no_run
//! # use velum::backend::{context::Context, text};
//! # fn example(gpu: &Context, camera: &velum::camera::Camera2D) -> Result<(), text::TextError> {
//! let system = text::TextSystem::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb);
//! let label = text::create(&system, text::TextDescription {
//!     content: "Bonjour", ..Default::default()
//! })?;
//! let batch = text::create_batch(&system)?;
//! let instance = text::Text::new(label, text::TextSpace::Screen);
//! let mut encoder = velum::backend::encoder::CommandEncoder::new(gpu, None);
//! text::prepare(encoder.retention_mut(), &batch, &[instance], &text::TextView {
//!     resolution: [800, 600], scale_factor: 1.0, camera,
//! })?;
//! // Dans une passe : text::draw(&batch, &mut pass)?;
//! drop(encoder); // Ici, aucune commande n'a été encodée.
//! # Ok(()) }
//! ```

mod context;
mod draw;
mod instance;
mod resource;

pub(crate) use draw::discard as reset_frame;

#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use context::TextSystem;
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use draw::{TextBatch, TextView, create_batch, discard, draw, prepare, submitted};
pub use glyphon::cosmic_text::Align;
pub use glyphon::{Family, Style, Weight, Wrap};
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use instance::{Text, TextClip, TextInstance, TextPlacement, TextSpace};
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use resource::{TextDescription, TextLayout, TextResource, create, set_layout, set_text};

#[derive(Debug)]
pub enum TextError
{
    ForeignSystem,
    Poisoned,
    InvalidLayout,
    InvalidView,
    InvalidPlacement,
    FramePending,
    NotPrepared,
    AlreadyDrawn,
    Prepare(glyphon::PrepareError),
    Render(glyphon::RenderError),
}

impl std::fmt::Display for TextError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::ForeignSystem => f.write_str("Text belongs to another text system"),
            Self::Poisoned      => f.write_str("Text context mutex is poisoned"),
            Self::InvalidLayout => f.write_str(
                "Text metrics must be finite and positive; width must be finite and nonnegative",
            ),
            Self::InvalidView => f.write_str("Invalid text viewport, DPI factor or camera"),
            Self::InvalidPlacement =>
            {
                f.write_str("Invalid text position, scale, anchor, color or clip rectangle")
            }
            Self::FramePending => f.write_str(
                "Submit or discard the pending text frame before preparing this batch again",
            ),
            Self::NotPrepared    => f.write_str("No successfully prepared text batch"),
            Self::AlreadyDrawn   => f.write_str("Text batch has already been drawn"),
            Self::Prepare(error) => write!(f, "Text preparation failed: {error}"),
            Self::Render(error)  => write!(f, "Text rendering failed: {error}"),
        }
    }
}

impl std::error::Error for TextError
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)>
    {
        match self
        {
            Self::Prepare(error) => Some(error),
            Self::Render(error)  => Some(error),
            _                    => None,
        }
    }
}

// #[cfg(test)]
// mod tests {
//     use super::*;

//     #[test]
//     fn autonomous_handles_repeated_text_and_failed_prepare_cleanup() {
//         let (device, queue) = wgpu::Device::noop(&Default::default());
//         let gpu = crate::backend::context::from_raw(device, queue);
//         let system = TextSystem::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
//         let other = TextSystem::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
//         let label = create(
//             &system,
//             TextDescription {
//                 content: "Velum",
//                 ..Default::default()
//             },
//         )
//         .unwrap();
//         let batch = create_batch(&system).unwrap();
//         let foreign = create(&other, TextDescription::default()).unwrap();
//         let camera = crate::camera::Camera2D::new();
//         let view = TextView {
//             resolution: [64, 64],
//             scale_factor: 1.0,
//             camera: &camera,
//         };
//         assert!(matches!(
//             prepare(&batch, &[Text::new(foreign, TextSpace::Screen)], &view),
//             Err(TextError::ForeignSystem)
//         ));
//         discard();
//         let instance = Text::new(label.clone(), TextSpace::Screen);
//         drop(system);
//         drop(gpu);
//         set_text(&label, "Retained").unwrap();
//         prepare(&batch, &[instance.clone(), instance.clone()], &view).unwrap();
//         assert!(matches!(
//             prepare(&batch, std::slice::from_ref(&instance), &view),
//             Err(TextError::FramePending)
//         ));
//         submitted();
//         prepare(&batch, std::slice::from_ref(&instance), &view).unwrap();
//         discard();
//     }
// }
