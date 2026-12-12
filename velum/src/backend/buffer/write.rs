// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::RegionError;

#[derive(Debug)]
pub enum WriteError
{
    Binding(RegionError),
    InvalidRange,
    UnalignedTransfer,
}
impl std::fmt::Display for WriteError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::Binding(e)   => e.fmt(f),
            Self::InvalidRange => f.write_str("Write exceeds the allocated buffer region"),
            Self::UnalignedTransfer =>
            {
                f.write_str("Buffer write offset and size must be multiples of four bytes")
            }
        }
    }
}
impl std::error::Error for WriteError
{
}
