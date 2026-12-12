// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

#[derive(Default)]
pub struct LoadOptions
{
    pub label:       Option<&'static str>,
    pub color_space: ColorSpace,
    pub mipmaps:     Mipmaps,
}

#[derive(Default)]
pub enum Mipmaps
{
    /// Un seul niveau.

    #[default]
    None,
    /// Tous les niveaux jusqu’à 1×1. Refusé si plusieurs niveaux sont nécessaires.

    FullChain,
    /// Nombre explicite, validé selon les dimensions. Seul un niveau est pris en charge.

    Levels(u32),
}

#[derive(Default)]
pub enum ColorSpace
{
    #[default]
    Srgb,
    Linear,
}


impl LoadOptions
{
    pub(super) fn validate(&self, width: u32, height: u32, limit: u32) -> Result<(), super::TextureError>
    {
        use super::TextureError;
        if width      == 0
            || height == 0
        {
            return Err(TextureError::InvalidDimensions);
        }
        if width      > limit
            || height > limit
        {
            return Err(TextureError::TextureDimensionTooBig
                {
                    limit: (limit, limit),
                    dim:   (width, height)
                });
        }
        self.mipmaps.level_count(width, height)?;
        Ok(())
    }
}
impl Mipmaps
{
    pub(super) fn level_count(&self, width: u32, height: u32) -> Result<u32, super::TextureError>
    {
        use super::TextureError;
        if width      == 0
            || height == 0
        {
            return Err(TextureError::InvalidDimensions);
        }
        let max = width.max(height).ilog2() + 1;
        let requested = match self
        {
            Self::None           => 1,
            Self::FullChain      => max,
            Self::Levels(levels) => *levels
        };
        if requested == 0
            || requested > max
        {
            return Err(TextureError::InvalidMipLevelCount
                {
                    requested,
                    max
                });
        }
        if requested != 1
        {
            return Err(TextureError::UnsupportedMipmaps
                {
                    requested
                });
        }
        Ok(requested)
    }
}
