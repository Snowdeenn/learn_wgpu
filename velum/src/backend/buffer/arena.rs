// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::AllocError;
use super::allocation::{Allocation, BufferPage};
use new_collection::Arena;

#[derive(Debug)]
pub(in crate::backend) struct BufferArena
{
    pub(super) allocations: Arena<Allocation>,
    pub(super) pages:       Vec<BufferPage>,
    free_pages:             Vec<(usize, u64)>,
    // (indice de page, taille en octets)
}

impl BufferArena
{
    pub(in crate::backend) const PAGE_SIZE: u64 = 1024 * 1024;

    pub fn new() -> Self
    {
        BufferArena
        {
            allocations: Arena::new(),
            pages:       Vec::new(),
            free_pages:  Vec::new(),
        }
    }

    pub(super) fn allocate(
        &mut self,
        device: &wgpu::Device,
        size: u64,
        usage: wgpu::BufferUsages,
    ) -> Result<new_collection::Id<Allocation>, AllocError>
    {
        if size > Self::PAGE_SIZE
        {
            return Err(AllocError::AllocationTooLarge
                {
                    requested: size,
                    page_size: Self::PAGE_SIZE,
                });
        }

        if size == 0
        {
            return Err(AllocError::InvalidBufferSize
                {
                    size
                });
        }

        let limits        = device.limits();
        let mut alignment = wgpu::COPY_BUFFER_ALIGNMENT;
        if usage.contains(wgpu::BufferUsages::UNIFORM)
        {
            alignment = alignment.max(u64::from(limits.min_uniform_buffer_offset_alignment));
        }
        if usage.contains(wgpu::BufferUsages::STORAGE)
        {
            alignment = alignment.max(u64::from(limits.min_storage_buffer_offset_alignment));
        }

        let create_page = || BufferPage
        {
            buffer: device.create_buffer(&wgpu::BufferDescriptor
                {
                    label:              Some("Velum typed allocation page"),
                    size:               Self::PAGE_SIZE,
                    usage:              usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
            size:        Self::PAGE_SIZE,
            next_offset: 0,
            allocations: 0,
        };

        let free_page_position = self
            .free_pages
            .iter()
            .position(|&(idx, page_size)|
            {
                size <= page_size && self.pages[idx].buffer.usage().contains(usage)
            });
        let mut idx = free_page_position
            .map(|position| self.free_pages[position].0)
            .unwrap_or(0);

        let alloc = loop
        {
            match self.pages.get(idx)
            {
                Some(page) if page.allocations == 0 =>
                {
                    // Une nouvelle génération de stockage est indispensable :
                    // des commandes non soumises peuvent encore lire l'ancienne.
                    // Ne jamais réécrire l'ancien buffer ni appeler destroy().
                    self.pages[idx] = create_page();
                    self.free_pages.retain(|&(index, _)| index != idx);
                }
                Some(page) if page.buffer.usage().contains(usage) => (),
                Some(_) =>
                {
                    idx += 1;
                    continue;
                }
                None =>
                {
                    self.pages.push(create_page());
                }
            }
            let page  = self.pages.get_mut(idx).unwrap();
            let start = align_up(page.next_offset, alignment)?;
            let end = start
                .checked_add(size)
                .ok_or(AllocError::OffsetOverflow
                {
                    offset: start,
                    size,
                })?;

            if end <= page.size
            {
                page.next_offset  = end;
                page.allocations += 1;
                self.free_pages.retain(|&(index, _)| index != idx);
                break Allocation
                {
                    page:   idx,
                    offset: start,
                    size,
                };
            }
            idx += 1;
        };

        let alloc_id = self.allocations.insert(alloc);
        Ok(alloc_id)
    }

    pub(super) fn deallocate(&mut self, id: new_collection::Id<Allocation>)
    {
        let Some(alloc) = self.allocations.get(id) else
        {
            tracing::error!("Invalid or unknow Id {}", id);
            return;
        };
        let page = self.pages.get_mut(alloc.page).unwrap();
        page.allocations -= 1;

        if page.allocations == 0
        {
            page.next_offset = 0;
            self.free_pages.push((alloc.page, page.size));
        }
        self.allocations.remove(id);
    }
}

fn align_up(offset: u64, alignment: u64) -> Result<u64, AllocError>
{
    let remainder = offset % alignment;
    if remainder == 0
    {
        Ok(offset)
    }
    else
    {
        offset
            .checked_add(alignment - remainder)
            .ok_or(AllocError::AlignmentOverflow
            {
                offset,
                alignment
            })
    }
}
