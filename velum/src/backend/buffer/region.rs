// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{Buffer, BufferKind, allocator::AllocationLease};
use crate::backend::{RenderError, RenderResult, context::Context};
use std::{ops::Range, sync::Arc};

/// Vue propriétaire d'une allocation, ou d'un buffer wgpu importé.
/// Les clones et sous-régions partagent la propriété du stockage.
#[derive(Clone)]
pub struct BufferRegion
{
    pub(crate) buffer:      wgpu::Buffer,
    pub(crate) bytes:       Range<u64>,
    pub(super) context:     Context,
    pub(super) _allocation: Option<Arc<AllocationLease>>,
}

impl BufferRegion
{
    pub fn from_buffer<T, K: BufferKind>(buffer: &Buffer<T, K>) -> RenderResult<Self>
    {
        let (raw, bytes) = buffer
            .try_raw_region()
            .map_err(|e| RenderError::new("buffer region", e.to_string()))?;
        Ok(Self
            {
                buffer: raw,
                bytes,
                context:     buffer.context().clone(),
                _allocation: Some(buffer.allocation.clone()),
            })
    }

    pub fn context(&self) -> &Context
    {
        &self.context
    }

    /// Importe une plage d’un buffer GPU dédié. L’appelant ne doit ni détruire

    /// ce buffer ni recycler sa mémoire pendant son utilisation. Pour une

    /// allocation Velum, utiliser [`Self::from_buffer`].

    pub fn import(context: &Context, buffer: wgpu::Buffer, bytes: Range<u64>,) -> RenderResult<Self>
    {
        if bytes.start >= bytes.end
            || bytes.end > buffer.size()
        {
            return Err(RenderError::new("buffer region", "range outside buffer"));
        }
        validate_import(context, &buffer)?;
        Ok(Self
            {
                buffer,
                bytes,
                context:     context.clone(),
                _allocation: None,
            })
    }
    /// Limite la vue à une plage non vide, en octets, relative à son début.

    /// Renvoie une erreur si la plage dépasse la région courante.

    pub fn subregion(&self, bytes: Range<u64>) -> RenderResult<Self>
    {
        if bytes.start >= bytes.end
            || bytes.end > self.len()
        {
            return Err(RenderError::new(
                    "buffer region",
                    "range outside allocation",
                ));
        }
        let mut result = self.clone();
        result.bytes = self.bytes.start + bytes.start..self.bytes.start + bytes.end;
        Ok(result)
    }
    pub fn len(&self) -> u64
    {
        self.bytes.end - self.bytes.start
    }
    pub fn is_empty(&self) -> bool
    {
        self.len() == 0
    }
    pub fn raw_region(&self) -> (&wgpu::Buffer, Range<u64>)
    {
        (&self.buffer, self.bytes.clone())
    }

    pub fn offset(&self) -> u64
    {
        self.bytes.start
    }

    pub fn is_aligned(&self, alignment: u64) -> bool
    {
        alignment != 0 && self.offset().is_multiple_of(alignment)
    }
    pub fn validate_device(&self, context: &Context, usage: wgpu::BufferUsages,) -> RenderResult<()>
    {
        if !self.context.same_device(context)
        {
            return Err(RenderError::new("buffer region", "GPU context mismatch"));
        }
        if !self.buffer.usage().contains(usage)
        {
            return Err(RenderError::new("buffer region", "missing buffer usage"));
        }
        Ok(())
    }
}

impl PartialEq for BufferRegion
{
    fn eq(&self, rhs: &Self) -> bool
    {
        self.context.same_device(&rhs.context)
        && self.buffer
        == rhs.buffer
        && self.bytes
        == rhs.bytes
    }
}

// Vérifie l'origine du handle importé via la validation wgpu, sans soumettre
// de commandes ni modifier le contenu du buffer.
fn validate_import(context: &Context, buffer: &wgpu::Buffer) -> RenderResult<()>
{
    let usage  = buffer.usage();
    let device = &context.device;
    crate::backend::checked(device, "buffer import", || -> RenderResult<()>
        {
            if usage.intersects(wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::STORAGE)
            {
                let ty = if usage.contains(wgpu::BufferUsages::UNIFORM)
                {
                    wgpu::BufferBindingType::Uniform
                }
                else
                {
                    wgpu::BufferBindingType::Storage
                    {
                        read_only: true
                    }
                };
                let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor
                    {
                        label: Some("Buffer import validation"),
                        entries: &[wgpu::BindGroupLayoutEntry
                        {
                            binding:    0,
                            visibility: wgpu::ShaderStages::COMPUTE,
                            ty: wgpu::BindingType::Buffer
                            {
                                ty,
                                has_dynamic_offset: false,
                                min_binding_size:   None,
                            },
                            count: None,
                        }],
                    });
                let _ = device.create_bind_group(&wgpu::BindGroupDescriptor
                    {
                        label:  Some("Buffer import validation"),
                        layout: &layout,
                        entries: &[wgpu::BindGroupEntry
                        {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding
                                {
                                    buffer,
                                    offset: 0,
                                    size:   wgpu::BufferSize::new(buffer.size().min(4)),
                                }),
                        }],
                    });
            }
            else if usage.intersects(wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX)
            {
                let texture = device.create_texture(&wgpu::TextureDescriptor
                    {
                        label: Some("Buffer import validation"),
                        size: wgpu::Extent3d
                        {
                            width:                 1,
                            height:                1,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count:    1,
                        dimension:       wgpu::TextureDimension::D2,
                        format:          wgpu::TextureFormat::Rgba8Unorm,
                        usage:           wgpu::TextureUsages::RENDER_ATTACHMENT,
                        view_formats:    &[],
                    });
                let view        = texture.create_view(&Default::default());
                let mut encoder = device.create_command_encoder(&Default::default());
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor
                        {
                            label: Some("Buffer import validation"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment
                                {
                                    view:           &view,
                                    depth_slice:    None,
                                    resolve_target: None,
                                    ops: wgpu::Operations
                                    {
                                        load:  wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                        store: wgpu::StoreOp::Discard,
                                    },
                                })],
                            ..Default::default()
                        });
                    if usage.contains(wgpu::BufferUsages::VERTEX)
                    {
                        pass.set_vertex_buffer(0, buffer.slice(..));
                    }
                    else
                    {
                        pass.set_index_buffer(buffer.slice(..), wgpu::IndexFormat::Uint16);
                    }
                }
                let _ = encoder.finish();
            }
            else if usage.intersects(wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST)
            {
                let scratch = device.create_buffer(&wgpu::BufferDescriptor
                    {
                        label:              Some("Buffer import validation"),
                        size:               4,
                        usage:              wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                let mut encoder = device.create_command_encoder(&Default::default());
                if usage.contains(wgpu::BufferUsages::COPY_SRC)
                {
                    encoder.copy_buffer_to_buffer(buffer, 0, &scratch, 0, 0);
                }
                else
                {
                    encoder.copy_buffer_to_buffer(&scratch, 0, buffer, 0, 0);
                }
                let _ = encoder.finish();
            }
            else
            {
                return Err(RenderError::new(
                        "buffer import",
                        "buffer requires a bindable, vertex, index or copy usage for device validation",
                    ));
            }
            Ok(())
        })?
}
