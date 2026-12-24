// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::sync::Arc;
use crate::backend::{context::Context, bind_group::Bindable};
#[derive(Debug, Clone)]
pub struct Texture
{
    pub(super) inner: Arc<TextureInner>
}
#[derive(Debug)]
pub(super) struct TextureInner
{
    pub context: Context,
    pub raw:     wgpu::Texture,
    pub view:    wgpu::TextureView
}
impl Texture
{
    /// Import a texture created by this context's device.

    pub fn from_raw(context: &Context, raw: wgpu::Texture) -> Self
    {
        let view = raw.create_view(&Default::default());
        Self
        {
            inner: Arc::new(TextureInner
                {
                    context: context.clone(),
                    raw,
                    view
                })
        }
    }
    pub fn as_raw(&self) -> &wgpu::Texture
    {
        &self.inner.raw
    }
    pub fn context(&self) -> &Context
    {
        &self.inner.context
    }
    pub fn same_texture(&self, other: &Self) -> bool
    {
        self.context().same_device(other.context()) && self.inner.raw == other.inner.raw
    }
    pub fn view(&self) -> &wgpu::TextureView
    {
        &self.inner.view
    }
    pub(crate) fn resolve_binding(&self) -> Result<&Self, crate::backend::buffer::BindingError>
    {
        Ok(self)
    }
}
#[derive(Debug, Clone)]
pub struct TextureView
{
    texture: Texture,
    raw:     wgpu::TextureView
}
impl TextureView
{
    pub fn as_raw(&self) -> &wgpu::TextureView
    {
        &self.raw
    }
    pub fn texture(&self) -> &Texture
    {
        &self.texture
    }
    pub fn context(&self) -> &Context
    {
        self.texture.context()
    }
}
pub fn view(texture: &Texture, desc: &wgpu::TextureViewDescriptor<'_>) -> TextureView
{
    TextureView
    {
        texture: texture.clone(),
        raw:     texture.as_raw().create_view(desc)
    }
}
pub fn create(context: &Context, desc: &wgpu::TextureDescriptor<'_>) -> Texture
{
    #[cfg(feature="profiling-metrics")]
    let _metrics =crate::profiling::mask_foreign(context);
    let texture  =Texture::from_raw(context, context.device().create_texture(desc));
    crate::velum_operation!(texture_creations);
    texture
}
impl Bindable for Texture
{
    fn binding_type(&self) -> wgpu::BindingType
    {
        wgpu::BindingType::Texture
        {
            sample_type: self
                .as_raw()
                .format()
                .sample_type(Some(wgpu::TextureAspect::All), None)
                .expect("Texture format cannot be sampled"),
            view_dimension: match self.as_raw().dimension()
            {
                wgpu::TextureDimension::D1 => wgpu::TextureViewDimension::D1,
                wgpu::TextureDimension::D2 if self.as_raw().depth_or_array_layers() > 1 => wgpu::TextureViewDimension::D2Array,
                wgpu::TextureDimension::D2 => wgpu::TextureViewDimension::D2,
                wgpu::TextureDimension::D3 => wgpu::TextureViewDimension::D3,
            },
            multisampled: self.as_raw().sample_count() > 1,
        }
    }
    fn binding_resource(&self) -> wgpu::BindingResource<'_>
    {
        wgpu::BindingResource::TextureView(self.view())
    }
}
