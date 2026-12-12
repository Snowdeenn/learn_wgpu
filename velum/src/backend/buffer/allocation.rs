// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

#[derive(Debug)]
pub(in crate::backend) struct BufferPage
{
    pub buffer:      wgpu::Buffer,
    pub size:        u64,
    pub next_offset: u64,
    pub allocations: u64,
}

#[derive(Debug)]
pub(in crate::backend) struct Allocation
{
    pub page:   usize,
    pub offset: u64,
    pub size:   u64,
}

#[derive(Debug)]
pub enum AllocError
{
    AllocationTooLarge
    {
        requested: u64,
        page_size: u64
    },
    AlignmentOverflow
    {
        offset:    u64,
        alignment: u64
    },
    OffsetOverflow
    {
        offset: u64,
        size:   u64
    },
    InvalidBufferSize
    {
        size: u64
    },
}

impl std::fmt::Display for AllocError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::AllocationTooLarge {
                requested,
                page_size,
            } => write!(
                f,
                "Allocation de {requested} octets supérieure à la capacité d'une page de {page_size} octets"
            ),
            Self::AlignmentOverflow { offset, alignment } => write!(
                f,
                "Débordement lors de l'alignement de l'offset {offset} sur {alignment} octets"
            ),
            Self::OffsetOverflow { offset, size } => write!(
                f,
                "Débordement lors du calcul de fin d'allocation pour l'offset {offset} et la taille {size}"
            ),
            Self::InvalidBufferSize { size } => write!(f, "Capacité donnée invalide {size}"),
        }
    }
}

impl std::error::Error for AllocError
{
}
