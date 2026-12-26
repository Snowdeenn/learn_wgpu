// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Buffers typés, allocation et écritures GPU.
//!
//! Chaque allocateur possède son arena et partage une connexion GPU.
//! Le type de buffer indique son usage et les
//! valeurs transférées doivent respecter le layout du shader. Les opérations
//! `try_*` permettent de traiter les erreurs d’accès ; certaines variantes
//! non faillibles paniquent lorsque l’allocation ou les bornes sont invalides.

//! ```no_run
//! # fn example(adapter: &wgpu::Adapter) -> Result<(), Box<dyn std::error::Error>> {
//! use velum::backend::{buffer::{self, BufferAllocator}, context};
//! let context = pollster::block_on(context::create(adapter, &Default::default()))?;
//! let allocator = BufferAllocator::new(&context);
//! let vertices = buffer::vertex::<[f32; 2]>(&allocator, 128)?;
//! buffer::write(&vertices, 0, &[[0.0, 0.0], [1.0, 0.0]]);
//! let region = vertices.region()?;
//! let other = vertices.clone();
//! drop(vertices);
//! // region et other conservent l'allocation et sa connexion GPU.
//! # Ok(())
//! # }
//! ```

mod allocation;
mod allocator;
#[cfg(feature="profiling-metrics")]
pub(crate) use allocator::aggregate;
mod arena;
mod binding;
#[allow(dead_code, reason = "Constructeur interne conserve pour les buffers wgpu dedies.")]
mod builder;
mod handle;
mod kind;
mod api;
mod region;
mod stats;
mod write;
mod descriptor;

pub use allocation::AllocError;
pub use allocator::BufferAllocator;
pub(in crate::backend) use arena::BufferArena;
pub use binding::{BindingError, RegionError};
#[allow(unused_imports)]
pub(in crate::backend) use builder::BufferBuilder;
pub use handle::Buffer;
pub use kind::*;
pub use api::*;
pub use region::BufferRegion;
pub use stats::BufferMemoryStats;
pub use write::WriteError;
pub use descriptor::BufferDescriptor;
