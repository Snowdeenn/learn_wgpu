// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::context::Context;

use super::{Comparison, Filtering, NonFiltering, Sampler, SamplerBuilder, SamplerError};
use super::resource::create;

pub fn filtering(context: &Context, label: &str) -> Result<Sampler<Filtering>, SamplerError>
{
    create(context, &wgpu::SamplerDescriptor
        {
            label:         Some(label),
            mag_filter:    wgpu::FilterMode::Linear,
            min_filter:    wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..SamplerBuilder::DEFAULT_DESCRIPTOR
        })
}

pub fn non_filtering(context: &Context, label: &str) -> Result<Sampler<NonFiltering>, SamplerError>
{
    create(context, &wgpu::SamplerDescriptor
        {
            label:         Some(label),
            mag_filter:    wgpu::FilterMode::Nearest,
            min_filter:    wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        })
}

pub fn comparison(
    context: &Context,
    label: &str,
    compare: wgpu::CompareFunction
) -> Result<Sampler<Comparison>, SamplerError>
{
    create(context, &wgpu::SamplerDescriptor
        {
            label:         Some(label),
            compare:       Some(compare),
            mag_filter:    wgpu::FilterMode::Linear,
            min_filter:    wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        })
}

pub fn pixel_art(context: &Context, label: &str) -> Result<Sampler<Filtering>, SamplerError>
{
    create(context, &wgpu::SamplerDescriptor
        {
            label:         Some(label),
            mag_filter:    wgpu::FilterMode::Nearest,
            min_filter:    wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..SamplerBuilder::DEFAULT_DESCRIPTOR
        })
}

pub fn nearest(context: &Context, label: &str) -> Result<Sampler<NonFiltering>, SamplerError>
{
    non_filtering(context, label)
}

pub fn bilinear(context: &Context, label: &str) -> Result<Sampler<Filtering>, SamplerError>
{
    create(context, &wgpu::SamplerDescriptor
        {
            label:         Some(label),
            mag_filter:    wgpu::FilterMode::Linear,
            min_filter:    wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..SamplerBuilder::DEFAULT_DESCRIPTOR
        })
}

pub fn trilinear(context: &Context, label: &str) -> Result<Sampler<Filtering>, SamplerError>
{
    filtering(context, label)
}

pub fn anisotropic(context: &Context, label: &str, anisotropy: u16,) -> Result<Sampler<Filtering>, SamplerError>
{
    assert!(
        (1..=16).contains(&anisotropy),
        "anisotropy must be between 1 and 16"
    );

    create(context, &wgpu::SamplerDescriptor
        {
            label:            Some(label),
            mag_filter:       wgpu::FilterMode::Linear,
            min_filter:       wgpu::FilterMode::Linear,
            mipmap_filter:    wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: anisotropy,
            ..SamplerBuilder::DEFAULT_DESCRIPTOR
        })
}

pub fn repeat(context: &Context, label: &str) -> Result<Sampler<Filtering>, SamplerError>
{
    create(context, &wgpu::SamplerDescriptor
        {
            label:          Some(label),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter:     wgpu::FilterMode::Linear,
            min_filter:     wgpu::FilterMode::Linear,
            mipmap_filter:  wgpu::MipmapFilterMode::Linear,
            ..SamplerBuilder::DEFAULT_DESCRIPTOR
        })
}

pub fn shadow(context: &Context, label: &str) -> Result<Sampler<Comparison>, SamplerError>
{
    comparison(context, label, wgpu::CompareFunction::LessEqual)
}
