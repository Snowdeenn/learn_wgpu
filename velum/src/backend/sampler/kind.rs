// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::SamplerError;

crate::create_marker!(Filtering, NonFiltering, Comparison);

pub trait SamplingKind
{
    const BINDING_TYPE: wgpu::SamplerBindingType;

    fn validate(desc: &wgpu::SamplerDescriptor<'_>,) -> Result<(), SamplerError>
    {
        use wgpu::SamplerBindingType::*;

        let filtering =
            desc.mag_filter
            == wgpu::FilterMode::Linear
            || desc.min_filter
            == wgpu::FilterMode::Linear
            || desc.mipmap_filter
            == wgpu::MipmapFilterMode::Linear;

        let comparison = desc.compare.is_some();

        match Self::BINDING_TYPE
        {
            Filtering if comparison =>
            {
                Err(SamplerError::UnexpectedComparison)
            }

            NonFiltering if comparison =>
            {
                Err(SamplerError::UnexpectedComparison)
            }

            NonFiltering if filtering || desc.anisotropy_clamp > 1 =>
            {
                Err(SamplerError::UnexpectedFiltering)
            }

            Comparison if !comparison =>
            {
                Err(SamplerError::MissingComparison)
            }

            _ => Ok(()),
        }
    }
}

impl SamplingKind for Filtering
{
    const BINDING_TYPE: wgpu::SamplerBindingType = wgpu::SamplerBindingType::Filtering;
}

impl SamplingKind for NonFiltering
{
    const BINDING_TYPE: wgpu::SamplerBindingType = wgpu::SamplerBindingType::NonFiltering;
}

impl SamplingKind for Comparison
{
    const BINDING_TYPE: wgpu::SamplerBindingType = wgpu::SamplerBindingType::Comparison;
}

