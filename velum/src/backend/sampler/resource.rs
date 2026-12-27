// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::{bind_group::Bindable, context::Context};

use super::{SamplerError, SamplingKind};

pub struct Sampler<K>
{
    context:  Context,
    raw:      wgpu::Sampler,
    _phantom: std::marker::PhantomData<K>,
}

impl<K> Sampler<K>
{
    pub(crate) fn resolve_binding(&self) -> Result<&Self, crate::backend::buffer::BindingError>
    {
        Ok(self)
    }

    pub fn as_raw(&self) -> &wgpu::Sampler
    {
        &self.raw
    }

    pub fn context(&self) -> &Context
    {
        &self.context
    }
}

impl<K: SamplingKind> Bindable for Sampler<K>
{
    fn binding_type(&self) -> wgpu::BindingType
    {
        wgpu::BindingType::Sampler(K::BINDING_TYPE)
    }

    fn binding_resource(&self) -> wgpu::BindingResource<'_>
    {
        wgpu::BindingResource::Sampler(&self.raw)
    }
}

pub(super) fn create<K: SamplingKind>(
    context: &Context,
    desc: &wgpu::SamplerDescriptor<'_>
) -> Result<Sampler<K>, SamplerError>
{
    K::validate(desc)?;

    Ok(Sampler
        {
            context:  context.clone(),
            raw:      context.device().create_sampler(desc),
            _phantom: std::marker::PhantomData,
        })
}

