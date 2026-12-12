// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

#[derive(Debug)]
pub enum TextureError
{
    Image(image::ImageError),
    EmptyArray,
    InvalidDimensions,
    UnsupportedMipmaps
    {
        requested: u32
    },
    InvalidArrayTexture,
    DimensionMismatch
    {
        layer:    usize,
        expected: (u32, u32),
        actual:   (u32, u32),
    },
    InvalidMipLevelCount
    {
        requested: u32,
        max:       u32,
    },
    LayerCountTooBig
    {
        limit: u32,
        count: u32,
    },
    TextureDimensionTooBig
    {
        limit: (u32, u32),
        dim:   (u32, u32),
    }
}

impl std::fmt::Display for TextureError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::Image(error) => error.fmt(f),
            Self::InvalidDimensions => f.write_str("Texture dimensions must be nonzero"),
            Self::UnsupportedMipmaps { requested } => write!(f, "Loading {requested} mip levels is not supported; select Mipmaps::None or Levels(1)"),
            Self::InvalidArrayTexture => f.write_str("An array requires a single-sample D2 texture"),
            Self::EmptyArray   => f.write_str("A texture array must contain at least one image"),
            Self::DimensionMismatch { layer, expected, actual } => write!(
                f,
                "Texture array layer {layer} has dimensions {}x{}, expected {}x{}",
                actual.0, actual.1, expected.0, expected.1
            ),
            Self::InvalidMipLevelCount { requested, max } => write!(
                f,
                "Invalid mip level count {requested}: expected a value between 1 and {max}"
            ),
            Self::LayerCountTooBig { limit, count} => write!(f, "Layer count: {count} exceed device limits: {limit}"),
            Self::TextureDimensionTooBig { limit, dim } => write!(
                f, 
                "Texture dimension: {dim:?}, exceeded device limits: {limit:?}"
            )
        }
    }
}

impl std::error::Error for TextureError
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)>
    {
        match self
        {
            Self::Image(error) => Some(error),
            _                  => None,
        }
    }
}

impl From<image::ImageError> for TextureError
{
    fn from(error: image::ImageError) -> Self
    {
        Self::Image(error)
    }
}

