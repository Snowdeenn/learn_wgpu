// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{allocator::AllocationLease, binding::ResolvedBuffer, *};
use crate::backend::{bind_group::Bindable, context::Context, RenderResult};
use std::{marker::PhantomData, sync::Arc};

/// Buffer typé propriétaire. Chaque clone ou région prolonge son allocation.
pub struct Buffer<T, K>
{
    pub(super) allocation: Arc<AllocationLease>,
    _phantom:              PhantomData<(T, K)>,
}

impl<T, K> Clone for Buffer<T, K>
{
    fn clone(&self) -> Self
    {
        Self
        {
            allocation: self.allocation.clone(),
            _phantom:   PhantomData,
        }
    }
}

impl<T, K: BufferKind> Buffer<T, K>
{
    pub(super) fn new(allocation: Arc<AllocationLease>) -> Self
    {
        Self
        {
            allocation,
            _phantom: PhantomData,
        }
    }

    pub fn context(&self) -> &Context
    {
        &self.allocation.allocator.context
    }

    pub fn region(&self) -> RenderResult<BufferRegion>
    {
        BufferRegion::from_buffer(self)
    }

    pub fn raw_region(&self) -> (wgpu::Buffer, std::ops::Range<u64>)
    {
        self.try_raw_region().expect("Missing buffer allocation")
    }

    pub fn try_raw_region(&self) -> Result<(wgpu::Buffer, std::ops::Range<u64>), RegionError>
    {
        let arena = self.allocation.allocator.arena.read().unwrap();
        let alloc = arena
            .allocations
            .get(self.allocation.id)
            .ok_or(BindingError::MissingAllocation)?;
        let buffer = arena.pages[alloc.page].buffer.clone();
        Ok((buffer, alloc.offset..alloc.offset + alloc.size))
    }
}

impl<T: bytemuck::Pod, K: BufferKind> Buffer<T, K>
{
    /// Écrit des éléments à un offset exprimé en octets.

    pub fn write(&self, offset: u64, values: &[T]) -> Result<(), WriteError>
    {
        try_write_buffer(self, offset, values)
    }
}

impl<T, K: BindableBufferKind> Buffer<T, K>
{
    pub fn resolve_binding(&self) -> Result<impl Bindable + use<T, K>, BindingError>
    {
        let (buffer, range) = self.try_raw_region().map_err(|_| BindingError::MissingAllocation)?;
        Ok(ResolvedBuffer::<K>
            {
                buffer,
                offset:      range.start,
                size:        range.end - range.start,
                _allocation: self.allocation.clone(),
                _marker:     PhantomData,
            })
    }
}
