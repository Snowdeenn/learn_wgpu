// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::profile_scope;

use super::*;

pub fn storage<T: bytemuck::Pod>(
    allocator: &BufferAllocator,
    capacity: u64,
) -> Result<Buffer<T, StorageRead>, AllocError>
{
    allocator.allocate(capacity)
}

pub fn storage_vertex<T: bytemuck::Pod>(
    allocator: &BufferAllocator,
    capacity: u64,
) -> Result<Buffer<T, StorageVertex>, AllocError>
{
    allocator.allocate(capacity)
}

pub fn storage_rw<T: bytemuck::Pod>(
    allocator: &BufferAllocator,
    capacity: u64,
) -> Result<Buffer<T, StorageReadWrite>, AllocError>
{
    allocator.allocate(capacity)
}

pub fn uniform<T: bytemuck::Pod>(allocator: &BufferAllocator, capacity: u64) -> Result<Buffer<T, Uniform>, AllocError>
{
    allocator.allocate(capacity)
}

pub fn vertex<T: bytemuck::Pod>(allocator: &BufferAllocator, capacity: u64) -> Result<Buffer<T, Vertex>, AllocError>
{
    allocator.allocate(capacity)
}

pub fn index<T: bytemuck::Pod>(allocator: &BufferAllocator, capacity: u64) -> Result<Buffer<T, Index>, AllocError>
{
    allocator.allocate(capacity)
}

pub fn allocate_in<T: bytemuck::Pod, K: BufferKind>(
    allocator: &BufferAllocator,
    capacity: u64,
) -> Result<Buffer<T, K>, AllocError>
{
    allocator.allocate(capacity)
}

/// Variante historique qui panique sur une écriture invalide.
pub fn write<T: bytemuck::Pod, K: BufferKind>(buffer: &Buffer<T, K>, offset: u64, values: &[T])
{
    try_write(buffer, offset, values).expect("Erreur lors de l'écriture du buffer")
}

pub fn try_write<T: bytemuck::Pod, K: BufferKind>(
    buffer: &Buffer<T, K>,
    offset: u64,
    values: &[T],
) -> Result<(), WriteError>
{
    let bytes = write_bytes(buffer, offset, bytemuck::cast_slice(values))?;
    #[cfg(feature="profiling-metrics")]
    let _metrics=crate::profiling::mask_foreign(buffer.context());
    crate::backend::report::record_buffer_write(buffer.context(), bytes);
    Ok(())
}

pub(in crate::backend) fn write_bytes<T, K: BufferKind>(
    buffer: &Buffer<T, K>,
    offset: u64,
    bytes: &[u8],
) -> Result<u64, WriteError>
{
    let _scope       = profile_scope!("buffer.write_bytes");
    let (raw, range) = buffer.try_raw_region().map_err(WriteError::Binding)?;
    if offset
        .checked_add(bytes.len() as u64)
        .is_none_or(|end| end > range.end - range.start)
    {
        return Err(WriteError::InvalidRange);
    }
    if offset                 % wgpu::COPY_BUFFER_ALIGNMENT                 != 0
        || bytes.len() as u64 % wgpu::COPY_BUFFER_ALIGNMENT != 0
    {
        return Err(WriteError::UnalignedTransfer);
    }
    buffer.context().queue.write_buffer(&raw, range.start + offset, bytes);
    Ok(bytes.len() as u64)
}

pub fn memory_stats(allocator: &BufferAllocator) -> BufferMemoryStats
{
    allocator.memory_stats()
}
