// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::{backend::{buffer, target::RenderTargetId, BufferRegion, RenderError, RenderResult}, SharedResource};

#[derive(Clone)]
pub enum BindingResource
{
    /// `size` is the binding window. Dynamic offsets must stay within `region`.

    Buffer
    {
        region: BufferRegion,
        size:   u64,
    },
    Sampler(wgpu::Sampler),
    /// Resolved every preparation; target revision/resize never leaves a stale view.

    Target(SharedResource<RenderTargetId>),
    /// A target managed by the caller; refreshed on every resolution.

    TargetReference(RenderTargetId),
    Texture(crate::backend::texture::TextureView),
    TextureArray(Vec<crate::backend::texture::TextureView>),
    SamplerArray(Vec<wgpu::Sampler>),
    BufferArray(Vec<BufferRegion>),
}
impl BindingResource
{
    pub fn buffer(region: BufferRegion) -> Self
    {
        let size = region.len();
        Self::Buffer
        {
            region,
            size
        }
    }
    pub fn uniform<T: bytemuck::Pod + Send + Sync + 'static>(
        allocator: &buffer::BufferAllocator,
        value: &T,
    ) -> RenderResult<Self>
    {
        let buffer = crate::backend::buffer::uniform::<T>(&allocator, 1)
            .map_err(|e| RenderError::new("material parameter", e.to_string()))?;

        crate::backend::buffer::try_write(&buffer, 0, std::slice::from_ref(value))
            .map_err(|e| RenderError::new("material parameter", e.to_string()))?;

        Ok(Self::buffer(BufferRegion::from_buffer(&buffer)?))
    }
}
