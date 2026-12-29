// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! GPU resources, materials and drawing operations.
//!
//! ```
//! use velum::backend::{
//!     geometry::Geometry,
//!     material::Material, pipeline::PipelineDescriptor,
//!     object::{PhaseId, RenderObject, RenderPhase},
//!     SortPolicy,
//! };
//!
//! let geometry = Geometry::generated( 0..3);
//! let phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
//! ```

pub mod bind_group;
pub mod buffer;
pub mod context;
pub mod depth;
pub mod frame_data;
pub mod pass;
pub mod pipeline;
pub mod encoder;
pub mod renderer;
pub mod report;
pub mod sampler;
pub mod target;
pub mod texture;
pub mod texture_format;

pub mod instances;
pub mod transform;

pub mod bindings;
pub mod geometry;
pub mod material;
mod material_macros;
pub mod object;
pub mod phase;
mod render;
pub mod graph;
pub mod shader;
pub mod sort;
pub mod sprite;
pub mod text;


pub use bindings::{
    BindingEntry, BindingResource, BindingSchema, BindingSet, BindingUse, GroupSchema,
};
pub use buffer::BufferRegion;
pub use geometry::{Geometry, IndexBuffer, VertexBuffer};
pub use instances::{GpuInstance, InstanceBinding, InstanceSource, InstanceStream, ObjectInstance};
pub use material::{Material};
pub use object::{PhaseId, PhaseOperation, RenderObject, RenderPhase};
pub use pipeline::{PipelineDescriptor, ShaderEntry, VertexLayout};
pub use render::{RenderError, RenderResult};
pub(crate) use render::{checked};
pub use sort::{DrawSortKey, SortPolicy};
pub use encoder::retention::FrameRetention;

pub use buffer::write;
pub use pipeline::{RenderPipeline, bind};
pub use renderer::select_surface_format;
pub use shader::{Shader};
#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use sprite::{
    Sprite, SpriteInstance, batch,
    submit_sprites, submit_sprite_batch, submit_sprite_batches,
};
pub use texture::{sprite_texture, sprite_array, sprite_atlas};

#[macro_export]
macro_rules! create_marker {
    ($($name:ident),* $(,)?) => {
        $(
            pub struct $name;
        )*
    };
}
