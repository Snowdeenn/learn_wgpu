// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{allocation::Allocation, AllocError, Buffer, BufferArena, BufferKind, BufferMemoryStats};
use crate::{backend::{BufferRegion, buffer::BufferDescriptor, context::Context}, profile_scope};
use new_collection::Id;
use std::sync::{Arc, RwLock};

/// Arena indépendante qui partage une connexion GPU avec ses allocations.
/// Cloner l'allocateur partage l'arena ; `new` crée une nouvelle arena.
#[derive(Clone)]
pub struct BufferAllocator
{
    pub(super) inner: Arc<BufferAllocatorInner>,
}

pub(super) struct BufferAllocatorInner
{
    pub context: Context,
    #[cfg(feature="profiling-metrics")]
    pub arena:   Arc<RwLock<BufferArena>>,
    #[cfg(not(feature="profiling-metrics"))]
    pub arena: RwLock<BufferArena>,
}

pub(super) struct AllocationLease
{
    pub id:        Id<Allocation>,
    pub allocator: Arc<BufferAllocatorInner>,
}

impl Drop for AllocationLease
{
    fn drop(&mut self)
    {
        // La page retirée ne sera jamais réécrite : wgpu conserve son stockage
        // pour tous les encodeurs, commandes et soumissions qui le référencent.
        self.allocator.arena.write().unwrap().deallocate(self.id);
        #[cfg(feature="profiling-metrics")]
        let _metrics=crate::profiling::mask_foreign(&self.allocator.context);
        crate::velum_operation!(deallocations);
    }
}

impl BufferAllocator
{
    pub fn new(context: &Context) -> Self
    {
        let allocator=Self
        {
            inner: Arc::new(BufferAllocatorInner
                {
                    context: context.clone(),
                    #[cfg(not(feature="profiling-metrics"))]
                    arena: RwLock::new(BufferArena::new()),
                    #[cfg(feature="profiling-metrics")]
                    arena:   Arc::new(RwLock::new(BufferArena::new())),
                }),
        };
        #[cfg(feature="profiling-metrics")]
        if let Ok(mut list)=context.allocators.lock()
        {
            list.retain(|w|w.strong_count()!=0);
            list.push(Arc::downgrade(&allocator.inner.arena));
        }
        allocator
    }

    pub fn context(&self) -> &Context
    {
        &self.inner.context
    }

    pub(super) fn allocate<T: bytemuck::Pod, K: BufferKind>(&self, capacity: u64) -> Result<Buffer<T, K>, AllocError>
    {
        let _scope = profile_scope!("buffer.allocate");
        let size = (std::mem::size_of::<T>() as u64)
            .checked_mul(capacity)
            .ok_or(AllocError::InvalidBufferSize
            {
                size: capacity
            })?;
        let id = self.inner.arena.write().unwrap().allocate(&self.inner.context.device, size, K::USAGE)?;
        #[cfg(feature="profiling-metrics")]
        let _metrics=crate::profiling::mask_foreign(self.context());
        crate::velum_operation!(allocations);
        Ok(Buffer::new(Arc::new(AllocationLease
                    {
                        id,
                        allocator: self.inner.clone()
                    })))
    }
    pub(crate) fn allocate_region(&self, desc: &BufferDescriptor) -> Result<BufferRegion, AllocError>
    {
        let _scope  = profile_scope!("buffer.allocate_region");
        let context = &self.inner.context;
        let arena   = &mut self.inner.arena.write().unwrap();
        let id      = arena.allocate(context.device(), desc.size, desc.usage)?;
        let alloc   = &arena.allocations[id];
        let buffer  = arena.pages[alloc.page].buffer.clone();
        let bytes   = alloc.offset..alloc.offset + alloc.size;
        let alloc_lease = Arc::new(AllocationLease
            {
                id,
                allocator: self.inner.clone()
            });

        Ok(BufferRegion
            {
                buffer,
                bytes,
                _allocation: Some(alloc_lease),
                context:     self.context().clone(),
            })
    }

    pub fn memory_stats(&self) -> BufferMemoryStats
    {
        let arena = self.inner.arena.read().unwrap();
        BufferMemoryStats
        {
            active_allocations:  arena.allocations.iter().count(),
            active_bytes:        arena.allocations.iter().map(|a| a.size).sum(),
            page_capacity_bytes: arena.pages.iter().map(|p| p.size).sum(),
        }
    }
}
#[cfg(feature="profiling-metrics")]
pub(crate) fn aggregate(context: &crate::backend::context::ContextInner)->Option<[u64;4]>
{
    let list       =context.allocators.try_lock().ok()?;
    let mut totals =[0u64;4];
    for owner in list.iter().filter_map(std::sync::Weak::upgrade)
    {
        let arena=owner.try_read().ok()?;
        for allocation in arena.allocations.iter()
        {
            totals[0]  =totals[0].saturating_add(allocation.size);
            totals[1] +=1;
        }
        for page in &arena.pages
        {
            totals[2]  =totals[2].saturating_add(page.size);
            totals[3] +=u64::from(page.allocations>0);
        }
    }
    Some(totals)
}
