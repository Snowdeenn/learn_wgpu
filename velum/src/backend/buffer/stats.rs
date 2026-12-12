// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BufferMemoryStats
{
    pub active_allocations: usize,
    pub active_bytes:       u64,
    /// Current allocator page capacity, including free space. Excludes retired wgpu storage.

    pub page_capacity_bytes: u64,
}
