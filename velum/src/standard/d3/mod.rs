// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Standard 3D rendering.

pub mod mesh;
mod wireframe;

pub use mesh::{Mesh3dPipelines, MeshGpu, MeshInstance};
pub use wireframe::{MeshGeometry, MeshVariants, RasterMode};

use crate::api::scene::RenderDataId;
use crate::backend::object;

crate::define_render_operation! {
    Mesh {
        meshes: Vec<RenderDataId<MeshVariants>>,
        mode: RenderDataId<RasterMode>,
    }
    execute(this, pass, frame) {
        let mode = *frame.require(this.mode)?;
        // Complete the depth buffer before drawing any overlay.
        if mode != RasterMode::Wireframe {
            for &id in &this.meshes {
                object::draw(&frame.require(id)?.fill, &[], pass)?;
            }
        }
        if mode != RasterMode::Fill {
            for &id in &this.meshes {
                let mesh = frame.require(id)?;
                let lines = if mode == RasterMode::Overlay { &mesh.overlay } else { &mesh.wire };
                object::draw(lines, &[], pass)?;
            }
        }
        Ok(())
    }
}
