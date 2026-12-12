// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::context::Context;
use wgpu::util::DeviceExt;

pub(in crate::backend) struct BufferBuilder<'a>
{
    data: Option<&'a [u8]>,
    desc: wgpu::BufferDescriptor<'a>,
}

impl<'a> BufferBuilder<'a>
{
    pub const DEFAULT_SIZE: u64 = 0;
    pub const DEFAULT_USAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE.union(wgpu::BufferUsages::COPY_DST);
    pub const DEFAULT_MAPPED_AT_CREATION: bool = false;
    pub const DEFAULT_BUFFER: wgpu::BufferDescriptor<'a> = wgpu::BufferDescriptor
    {
        label:              None,
        size:               Self::DEFAULT_SIZE,
        usage:              Self::DEFAULT_USAGE,
        mapped_at_creation: Self::DEFAULT_MAPPED_AT_CREATION,
    };

    pub fn new() -> Self
    {
        Self::default()
    }

    pub fn with_label(mut self, label: &'a str) -> Self
    {
        self.desc.label = Some(label);
        self
    }

    pub fn with_data(mut self, data: &'a [u8]) -> Self
    {
        self.data = Some(data);
        self
    }

    pub fn with_usages(mut self, usages: wgpu::BufferUsages) -> Self
    {
        self.desc.usage = usages;
        self
    }

    pub fn with_size(mut self, size: u64) -> Self
    {
        self.desc.size = size;
        self
    }

    pub fn build(self, context: &Context) -> wgpu::Buffer
    {
        let device = &context.device;

        match self.data
        {
            Some(data) => device.create_buffer_init(&wgpu::util::BufferInitDescriptor
                {
                    label:    self.desc.label,
                    contents: data,
                    usage:    self.desc.usage,
                }),
            None => device.create_buffer(&self.desc),
        }
    }
}

impl<'a> Default for BufferBuilder<'a>
{
    fn default() -> Self
    {
        Self
        {
            data: None,
            desc: Self::DEFAULT_BUFFER,
        }
    }
}
