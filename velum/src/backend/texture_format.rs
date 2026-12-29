// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Named wgpu texture formats for descriptors and pipelines.
//!
//! Availability and allowed usages depend on device features and format capabilities.

use wgpu::{AstcBlock, AstcChannel, TextureFormat};

macro_rules! formats {
    ($($name:ident = $value:expr,)+) => {
        $(pub const $name: TextureFormat = $value;)+

        /// All formats, including every ASTC block and channel combination.
        pub const ALL: &[TextureFormat] = &[$($name),+];

        #[cfg(test)]
        #[test]
        fn formats_are_unique_and_exhaustive()
        {
            let unique: std::collections::HashSet<_> = ALL.iter().copied().collect();
            assert_eq!(unique.len(), ALL.len());

            // A new wgpu variant must be added to the catalog.
            for &format in ALL
            {
                match format
                {
                    $($name => (),)+
                }
            }
        }
    };
}

formats! {
    // 8-bit color
    R8_UNORM = TextureFormat::R8Unorm,
    R8_SNORM = TextureFormat::R8Snorm,
    R8_UINT = TextureFormat::R8Uint,
    R8_SINT = TextureFormat::R8Sint,

    // 16-bit color
    R16_UINT = TextureFormat::R16Uint,
    R16_SINT = TextureFormat::R16Sint,
    R16_UNORM = TextureFormat::R16Unorm,
    R16_SNORM = TextureFormat::R16Snorm,
    R16_FLOAT = TextureFormat::R16Float,
    RG8_UNORM = TextureFormat::Rg8Unorm,
    RG8_SNORM = TextureFormat::Rg8Snorm,
    RG8_UINT = TextureFormat::Rg8Uint,
    RG8_SINT = TextureFormat::Rg8Sint,

    // 32-bit color
    R32_UINT = TextureFormat::R32Uint,
    R32_SINT = TextureFormat::R32Sint,
    R32_FLOAT = TextureFormat::R32Float,
    RG16_UINT = TextureFormat::Rg16Uint,
    RG16_SINT = TextureFormat::Rg16Sint,
    RG16_UNORM = TextureFormat::Rg16Unorm,
    RG16_SNORM = TextureFormat::Rg16Snorm,
    RG16_FLOAT = TextureFormat::Rg16Float,
    RGBA8_UNORM = TextureFormat::Rgba8Unorm,
    RGBA8_UNORM_SRGB = TextureFormat::Rgba8UnormSrgb,
    RGBA8_SNORM = TextureFormat::Rgba8Snorm,
    RGBA8_UINT = TextureFormat::Rgba8Uint,
    RGBA8_SINT = TextureFormat::Rgba8Sint,
    BGRA8_UNORM = TextureFormat::Bgra8Unorm,
    BGRA8_UNORM_SRGB = TextureFormat::Bgra8UnormSrgb,

    // Packed color
    RGB9E5_UFLOAT = TextureFormat::Rgb9e5Ufloat,
    RGB10A2_UINT = TextureFormat::Rgb10a2Uint,
    RGB10A2_UNORM = TextureFormat::Rgb10a2Unorm,
    RG11B10_UFLOAT = TextureFormat::Rg11b10Ufloat,

    // 64-bit color
    R64_UINT = TextureFormat::R64Uint,
    RG32_UINT = TextureFormat::Rg32Uint,
    RG32_SINT = TextureFormat::Rg32Sint,
    RG32_FLOAT = TextureFormat::Rg32Float,
    RGBA16_UINT = TextureFormat::Rgba16Uint,
    RGBA16_SINT = TextureFormat::Rgba16Sint,
    RGBA16_UNORM = TextureFormat::Rgba16Unorm,
    RGBA16_SNORM = TextureFormat::Rgba16Snorm,
    RGBA16_FLOAT = TextureFormat::Rgba16Float,

    // 128-bit color
    RGBA32_UINT = TextureFormat::Rgba32Uint,
    RGBA32_SINT = TextureFormat::Rgba32Sint,
    RGBA32_FLOAT = TextureFormat::Rgba32Float,

    // Depth and stencil
    STENCIL8 = TextureFormat::Stencil8,
    DEPTH16_UNORM = TextureFormat::Depth16Unorm,
    DEPTH24_PLUS = TextureFormat::Depth24Plus,
    DEPTH24_PLUS_STENCIL8 = TextureFormat::Depth24PlusStencil8,
    DEPTH32_FLOAT = TextureFormat::Depth32Float,
    DEPTH32_FLOAT_STENCIL8 = TextureFormat::Depth32FloatStencil8,

    // Multi-planar video
    NV12 = TextureFormat::NV12,
    P010 = TextureFormat::P010,

    // BC
    BC1_RGBA_UNORM = TextureFormat::Bc1RgbaUnorm,
    BC1_RGBA_UNORM_SRGB = TextureFormat::Bc1RgbaUnormSrgb,
    BC2_RGBA_UNORM = TextureFormat::Bc2RgbaUnorm,
    BC2_RGBA_UNORM_SRGB = TextureFormat::Bc2RgbaUnormSrgb,
    BC3_RGBA_UNORM = TextureFormat::Bc3RgbaUnorm,
    BC3_RGBA_UNORM_SRGB = TextureFormat::Bc3RgbaUnormSrgb,
    BC4_R_UNORM = TextureFormat::Bc4RUnorm,
    BC4_R_SNORM = TextureFormat::Bc4RSnorm,
    BC5_RG_UNORM = TextureFormat::Bc5RgUnorm,
    BC5_RG_SNORM = TextureFormat::Bc5RgSnorm,
    BC6H_RGB_UFLOAT = TextureFormat::Bc6hRgbUfloat,
    BC6H_RGB_FLOAT = TextureFormat::Bc6hRgbFloat,
    BC7_RGBA_UNORM = TextureFormat::Bc7RgbaUnorm,
    BC7_RGBA_UNORM_SRGB = TextureFormat::Bc7RgbaUnormSrgb,

    // ETC2
    ETC2_RGB8_UNORM = TextureFormat::Etc2Rgb8Unorm,
    ETC2_RGB8_UNORM_SRGB = TextureFormat::Etc2Rgb8UnormSrgb,
    ETC2_RGB8A1_UNORM = TextureFormat::Etc2Rgb8A1Unorm,
    ETC2_RGB8A1_UNORM_SRGB = TextureFormat::Etc2Rgb8A1UnormSrgb,
    ETC2_RGBA8_UNORM = TextureFormat::Etc2Rgba8Unorm,
    ETC2_RGBA8_UNORM_SRGB = TextureFormat::Etc2Rgba8UnormSrgb,

    // EAC
    EAC_R11_UNORM = TextureFormat::EacR11Unorm,
    EAC_R11_SNORM = TextureFormat::EacR11Snorm,
    EAC_RG11_UNORM = TextureFormat::EacRg11Unorm,
    EAC_RG11_SNORM = TextureFormat::EacRg11Snorm,

    // ASTC Unorm
    ASTC_4X4_UNORM = TextureFormat::Astc { block: AstcBlock::B4x4, channel: AstcChannel::Unorm },
    ASTC_5X4_UNORM = TextureFormat::Astc { block: AstcBlock::B5x4, channel: AstcChannel::Unorm },
    ASTC_5X5_UNORM = TextureFormat::Astc { block: AstcBlock::B5x5, channel: AstcChannel::Unorm },
    ASTC_6X5_UNORM = TextureFormat::Astc { block: AstcBlock::B6x5, channel: AstcChannel::Unorm },
    ASTC_6X6_UNORM = TextureFormat::Astc { block: AstcBlock::B6x6, channel: AstcChannel::Unorm },
    ASTC_8X5_UNORM = TextureFormat::Astc { block: AstcBlock::B8x5, channel: AstcChannel::Unorm },
    ASTC_8X6_UNORM = TextureFormat::Astc { block: AstcBlock::B8x6, channel: AstcChannel::Unorm },
    ASTC_8X8_UNORM = TextureFormat::Astc { block: AstcBlock::B8x8, channel: AstcChannel::Unorm },
    ASTC_10X5_UNORM = TextureFormat::Astc { block: AstcBlock::B10x5, channel: AstcChannel::Unorm },
    ASTC_10X6_UNORM = TextureFormat::Astc { block: AstcBlock::B10x6, channel: AstcChannel::Unorm },
    ASTC_10X8_UNORM = TextureFormat::Astc { block: AstcBlock::B10x8, channel: AstcChannel::Unorm },
    ASTC_10X10_UNORM = TextureFormat::Astc { block: AstcBlock::B10x10, channel: AstcChannel::Unorm },
    ASTC_12X10_UNORM = TextureFormat::Astc { block: AstcBlock::B12x10, channel: AstcChannel::Unorm },
    ASTC_12X12_UNORM = TextureFormat::Astc { block: AstcBlock::B12x12, channel: AstcChannel::Unorm },

    // ASTC UnormSrgb
    ASTC_4X4_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B4x4, channel: AstcChannel::UnormSrgb },
    ASTC_5X4_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B5x4, channel: AstcChannel::UnormSrgb },
    ASTC_5X5_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B5x5, channel: AstcChannel::UnormSrgb },
    ASTC_6X5_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B6x5, channel: AstcChannel::UnormSrgb },
    ASTC_6X6_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B6x6, channel: AstcChannel::UnormSrgb },
    ASTC_8X5_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B8x5, channel: AstcChannel::UnormSrgb },
    ASTC_8X6_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B8x6, channel: AstcChannel::UnormSrgb },
    ASTC_8X8_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B8x8, channel: AstcChannel::UnormSrgb },
    ASTC_10X5_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B10x5, channel: AstcChannel::UnormSrgb },
    ASTC_10X6_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B10x6, channel: AstcChannel::UnormSrgb },
    ASTC_10X8_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B10x8, channel: AstcChannel::UnormSrgb },
    ASTC_10X10_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B10x10, channel: AstcChannel::UnormSrgb },
    ASTC_12X10_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B12x10, channel: AstcChannel::UnormSrgb },
    ASTC_12X12_UNORM_SRGB = TextureFormat::Astc { block: AstcBlock::B12x12, channel: AstcChannel::UnormSrgb },

    // ASTC Hdr
    ASTC_4X4_HDR = TextureFormat::Astc { block: AstcBlock::B4x4, channel: AstcChannel::Hdr },
    ASTC_5X4_HDR = TextureFormat::Astc { block: AstcBlock::B5x4, channel: AstcChannel::Hdr },
    ASTC_5X5_HDR = TextureFormat::Astc { block: AstcBlock::B5x5, channel: AstcChannel::Hdr },
    ASTC_6X5_HDR = TextureFormat::Astc { block: AstcBlock::B6x5, channel: AstcChannel::Hdr },
    ASTC_6X6_HDR = TextureFormat::Astc { block: AstcBlock::B6x6, channel: AstcChannel::Hdr },
    ASTC_8X5_HDR = TextureFormat::Astc { block: AstcBlock::B8x5, channel: AstcChannel::Hdr },
    ASTC_8X6_HDR = TextureFormat::Astc { block: AstcBlock::B8x6, channel: AstcChannel::Hdr },
    ASTC_8X8_HDR = TextureFormat::Astc { block: AstcBlock::B8x8, channel: AstcChannel::Hdr },
    ASTC_10X5_HDR = TextureFormat::Astc { block: AstcBlock::B10x5, channel: AstcChannel::Hdr },
    ASTC_10X6_HDR = TextureFormat::Astc { block: AstcBlock::B10x6, channel: AstcChannel::Hdr },
    ASTC_10X8_HDR = TextureFormat::Astc { block: AstcBlock::B10x8, channel: AstcChannel::Hdr },
    ASTC_10X10_HDR = TextureFormat::Astc { block: AstcBlock::B10x10, channel: AstcChannel::Hdr },
    ASTC_12X10_HDR = TextureFormat::Astc { block: AstcBlock::B12x10, channel: AstcChannel::Hdr },
    ASTC_12X12_HDR = TextureFormat::Astc { block: AstcBlock::B12x12, channel: AstcChannel::Hdr },
}
