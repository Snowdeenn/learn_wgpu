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

use crate::backend::{RenderError, RenderResult, texture::{self}};

use super::texture::Texture;

use std::sync::{Arc, Weak, RwLock};
use crate::backend::context::Context;

#[derive(Clone)]
pub struct RenderTarget
{
    inner: Arc<RenderTargetInner>,
}

struct RenderTargetInner
{
    context: Context,
    state:   RwLock<RenderTargetState>,
}

struct RenderTargetState
{
    texture:    Texture,
    revision:   u64,
    descriptor: RenderTargetDescriptor,
}

#[derive(Clone)]
pub struct WeakRenderTarget
{
    inner: Weak<RenderTargetInner>,
}

impl RenderTarget
{
    pub fn context(&self) -> &Context
    {
        &self.inner.context
    }
    pub fn texture(&self) -> Texture
    {
        self.inner.state.read().unwrap().texture.clone()
    }
    pub fn revision(&self) -> u64
    {
        self.inner.state.read().unwrap().revision
    }
    pub fn descriptor(&self) -> RenderTargetDescriptor
    {
        self.inner.state.read().unwrap().descriptor
    }
    pub fn size_policy(&self) -> TargetSize
    {
        self.descriptor().size
    }
    pub fn size(&self) -> [u32; 2]
    {
        let state = self.inner.state.read().unwrap();
        let size  = state.texture.as_raw().size();

        [size.width, size.height]
    }
    pub fn same_target(&self, other: &Self) -> bool
    {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
    pub fn snapshot(&self) -> (Texture, u64)
    {
        let state = self.inner.state.read().unwrap();

        (state.texture.clone(), state.revision)
    }
    pub fn downgrade(&self) -> WeakRenderTarget
    {
        WeakRenderTarget
        {
            inner: Arc::downgrade(&self.inner),
        }
    }
}

impl WeakRenderTarget
{
    pub fn upgrade(&self) -> Option<RenderTarget>
    {
        self
            .inner
            .upgrade()
            .map(|inner|
            {
                RenderTarget
                {
                    inner
                }
            })
    }

    pub fn same_target(&self, target: &RenderTarget) -> bool
    {
        self.inner.as_ptr() == Arc::as_ptr(&target.inner)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetSize
{
    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    Fixed
    {
        width:  u32,
        height: u32,
    },
    Window
    {
        width:  u32,
        height: u32,
    },
}

impl TargetSize
{
    pub fn extent(&self) -> wgpu::Extent3d
    {
        let (width, height) = match *self
        {
            Self::Fixed { width, height }
            | Self::Window { width, height } => (width, height),
        };

        wgpu::Extent3d
        {
            width,
            height,
            depth_or_array_layers: 1,
        }
    }

    pub fn is_window(&self) -> bool
    {
        matches!(self, Self::Window { .. })
    }
}

#[derive(Clone)]
pub enum PassTarget
{
    Offscreen(RenderTarget),
    Surface,
}

impl From<RenderTarget> for PassTarget
{
    fn from(target: RenderTarget) -> Self
    {
        Self::Offscreen(target)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RenderTargetDescriptor
{
    pub label:        &'static str,
    pub size:         TargetSize,
    pub format:       wgpu::TextureFormat,
    pub usage:        wgpu::TextureUsages,
    pub sample_count: u32,
}

fn create_texture(context: &Context, desc: &RenderTargetDescriptor,) -> RenderResult<Texture>
{
    validate_descriptor(desc, &context.device().limits())?;

    let size = desc.size.extent();

    if size.width      == 0
        || size.height == 0
    {
        return Err(RenderError::new(
                "render target",
                "render target size must be nonzero",
            ));
    }

    let texture = texture::create(context, &wgpu::TextureDescriptor
        {
            label:  Some(desc.label),
            format: desc.format,
            size,
            usage:           desc.usage,
            sample_count:    desc.sample_count,
            view_formats:    &[],
            dimension:       wgpu::TextureDimension::D2,
            mip_level_count: 1,
        });

    Ok(texture)
}
fn validate_descriptor(desc: &RenderTargetDescriptor, limits: &wgpu::Limits,) -> RenderResult<()>
{
    let size = desc.size.extent();

    if size.width      == 0
        || size.height == 0
    {
        return Err(RenderError::new(
                "render target",
                "render target size must be nonzero",
            ));
    }

    if size.width      > limits.max_texture_dimension_2d
        || size.height > limits.max_texture_dimension_2d
    {
        return Err(RenderError::new(
                "render target",
                "render target size exceeds device limits",
            ));
    }

    if !desc.usage.contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
    {
        return Err(RenderError::new(
                "render target",
                "render target requires RENDER_ATTACHMENT usage",
            ));
    }

    if desc.sample_count == 0
    {
        return Err(RenderError::new(
                "render target",
                "sample count must be nonzero",
            ));
    }

    Ok(())
}
pub fn create_target(context: &Context, desc: &RenderTargetDescriptor,) -> RenderResult<RenderTarget>
{
    let texture = create_texture(context, desc)?;

    Ok(RenderTarget
        {
            inner: Arc::new(RenderTargetInner
                {
                    context: context.clone(),
                    state: RwLock::new(RenderTargetState
                        {
                            texture,
                            revision:   0,
                            descriptor: *desc,
                        }),
                }),
        })
}
pub fn resize(target: &RenderTarget, width: u32, height: u32,) -> RenderResult<()>
{
    let mut state = target.inner.state.write().unwrap();

    let mut descriptor = state.descriptor;

    descriptor.size = match descriptor.size
    {
        TargetSize::Fixed { .. } =>
            TargetSize::Fixed
        {
            width,
            height
        },

        TargetSize::Window { .. } =>
            TargetSize::Window
        {
            width,
            height
        },
    };

    if descriptor.size == state.descriptor.size
    {
        return Ok(());
    }

    let revision = state
        .revision
        .checked_add(1)
        .ok_or_else(|| RenderError::new(
            "render target",
            "render target revision overflow",
        ))?;

    let texture = create_texture(target.context(), &descriptor)?;

    *state = RenderTargetState
    {
        texture,
        revision,
        descriptor,
    };

    Ok(())
}

impl std::fmt::Debug for RenderTarget
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        f
            .debug_struct("RenderTarget")
            .field("descriptor", &self.descriptor())
            .field("revision", &self.revision())
            .finish()
    }
}
impl From<RenderTargetId> for PassTarget
{
    fn from(id: RenderTargetId) -> Self
    {
        Self::Offscreen(id.into())
    }
}

impl From<RenderTargetId> for RenderTarget
{
    fn from(id: RenderTargetId) -> Self
    {
        get(id).expect("Unknown render target").as_ref().clone()
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn shared_targets_follow_resize_and_keep_texture_snapshots()
    {
        let (device, queue) = wgpu::Device::noop(&Default::default());
        let context         = Context::from_device(device, queue);
        let target = create_target(&context, &RenderTargetDescriptor
            {
                label: "Shared target regression",
                size: TargetSize::Window
                {
                    width:  4,
                    height: 4
                },
                format:       wgpu::TextureFormat::Rgba8Unorm,
                usage:        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                sample_count: 1,
            })
            .unwrap();
        let shared               = target.clone();
        let (original, revision) = target.snapshot();
        resize(&target, 8, 8).unwrap();
        assert!(target.same_target(&shared));
        assert_eq!(shared.size(), [8, 8]);
        assert_eq!(shared.revision(), revision + 1);
        assert_eq!(original.as_raw().size().width, 4);
        resize(&shared, 8, 8).unwrap();
        assert_eq!(target.revision(), revision + 1);
        assert!(resize(&shared, 0, 8).is_err());
        assert_eq!(target.size(), [8, 8]);
        assert_eq!(target.revision(), revision + 1);
        drop(target);
        resize(&shared, 16, 16).unwrap();
        assert_eq!(shared.size(), [16, 16]);
    }
}
