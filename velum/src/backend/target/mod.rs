//! Cibles de rendu et politique de redimensionnement.
//!
//! `register` conserve une cible dans le registre et retourne son propriétaire ;
//! `create_target` crée une cible non inscrite. Les cibles `TargetSize::Window`
//! suivent le resize du renderer ; les cibles fixes gardent leurs dimensions.
//! Un identifiant de cible ne possède pas sa texture.

mod storage;

#[allow(
    unused_imports,
    reason = "Reexport de l'API du moteur, non utilise par la scene actuelle."
)]
pub use storage::{RenderTargetId, get, register, remove, resize_window_targets};

use crate::backend::texture::TextureBuilder;

use super::texture::Texture;

pub struct RenderTarget {
    context_id: Option<crate::backend::context::ContextId>,
    texture: Texture,
    revision: u64,
    descriptor: RenderTargetDescriptor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetSize {
    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    Fixed {
        width: u32,
        height: u32,
    },
    Window {
        width: u32,
        height: u32,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum PassTarget {
    Offscreen(RenderTargetId),
    Surface,
}

impl From<RenderTargetId> for PassTarget {
    fn from(id: RenderTargetId) -> Self {
        Self::Offscreen(id)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RenderTargetDescriptor {
    pub label: &'static str,
    pub size: TargetSize,
    pub format: wgpu::TextureFormat,
    pub usage: wgpu::TextureUsages,
    pub sample_count: u32,
}

impl RenderTarget {
    pub fn context_id(&self) -> Option<crate::backend::context::ContextId> {
        self.context_id
    }

    pub fn texture(&self) -> &Texture {
        &self.texture
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn size_policy(&self) -> TargetSize {
        self.descriptor.size
    }

    pub fn size(&self) -> [u32; 2] {
        let size = self.texture.as_raw().size();
        [size.width, size.height]
    }

    fn resized(&self, width: u32, height: u32) -> Self {
        let mut descriptor = self.descriptor;
        descriptor.size = TargetSize::Window { width, height };
        let mut target = create_target(self.context_id, &descriptor);
        target.revision = self
            .revision
            .checked_add(1)
            .expect("Target revision overflow");
        target
    }
}

pub fn create_target(context_id: Option<crate::backend::context::ContextId>, desc: &RenderTargetDescriptor) -> RenderTarget {
    let size = match desc.size {
        TargetSize::Fixed { width, height } => wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TargetSize::Window { width, height } => wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    };

    assert!(
        size.width > 0 && size.height > 0,
        "Render target size must be nonzero"
    );

    let raw = TextureBuilder::new()
        .with_label(desc.label)
        .with_format(desc.format)
        .with_size(size)
        .with_usage(desc.usage)
        .with_sample_count(desc.sample_count)
        .with_view_formats(&[])
        .build_in(context_id);

    let texture = Texture::from_raw(&crate::backend::context::context(context_id), raw);

    RenderTarget {
        context_id,
        texture,
        revision: 0,
        descriptor: *desc,
    }
}
