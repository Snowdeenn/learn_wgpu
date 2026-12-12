// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::BindableBufferKind;
use crate::backend::bind_group::Bindable;

pub(super) struct ResolvedBuffer<K>
{
    pub(super) _allocation: std::sync::Arc<super::allocator::AllocationLease>,
    pub(super) buffer:      wgpu::Buffer,
    pub(super) offset:      u64,
    pub(super) size:        u64,
    pub(super) _marker:     std::marker::PhantomData<K>,
}

#[derive(Debug)]
pub enum BindingError
{
    MissingAllocation,
    MissingPage,
    DeviceMismatch,
}

impl std::fmt::Display for BindingError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        f.write_str(match self
            {
                Self::MissingAllocation => "Buffer allocation is missing",
                Self::MissingPage       => "Buffer page is missing",
                Self::DeviceMismatch    => "Buffer belongs to another device",
            })
    }
}
impl std::error::Error for BindingError
{
}

#[derive(Debug)]
pub enum RegionError
{
    Binding(BindingError),
}
impl From<BindingError> for RegionError
{
    fn from(error: BindingError) -> Self
    {
        Self::Binding(error)
    }
}
impl std::fmt::Display for RegionError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::Binding(e)     => e.fmt(f),
        }
    }
}
impl std::error::Error for RegionError
{
}

impl<K: BindableBufferKind> Bindable for ResolvedBuffer<K>
{
    fn validate_device(&self, device: &wgpu::Device) -> Result<(), BindingError>
    {
        if self._allocation.allocator.context.device != *device
        {
            return Err(BindingError::DeviceMismatch);
        }
        Ok(())
    }

    fn binding_type(&self) -> wgpu::BindingType
    {
        wgpu::BindingType::Buffer
        {
            ty:                 K::BINDING_TYPE,
            has_dynamic_offset: false,
            min_binding_size:   None,
        }
    }

    fn binding_resource(&self) -> wgpu::BindingResource<'_>
    {
        let size = wgpu::BufferSize::new(self.size)
            .expect("Une région liée doit avoir une taille non nulle");

        wgpu::BindingResource::Buffer(wgpu::BufferBinding
            {
                buffer: &self.buffer,
                offset: self.offset,
                size:   Some(size),
            })
    }
}
