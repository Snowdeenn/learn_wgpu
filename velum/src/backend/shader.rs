// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::{path::Path, sync::Arc};

use crate::backend::context::Context;

pub struct Shader
{
    inner: Arc<ShaderInner>,
}

impl Shader
{
    pub fn context(&self) -> &Context
    {
        &self.inner.context
    }

    pub fn module(&self) -> wgpu::ShaderModule
    {
        self.inner.module.clone()
    }
}

struct ShaderInner
{
    context: Context,
    module:  wgpu::ShaderModule,
}

pub fn create(context: &Context, descriptor: wgpu::ShaderModuleDescriptor<'_>) -> Shader
{
    Shader
    {
        inner: Arc::new(ShaderInner
            {
                context: context.clone(),
                module:  context.device().create_shader_module(descriptor),
            }),
    }
}

pub fn from_file(context: &Context, label: Option<&str>, path: impl AsRef<Path>) -> Result<Shader, std::io::Error>
{
    let source = std::fs::read_to_string(path)?;
    let desc = wgpu::ShaderModuleDescriptor
    {
        label,
        source: wgpu::ShaderSource::Wgsl(source.into()),
    };

    Ok(Shader
        {
            inner: Arc::new(ShaderInner
                {
                    context: context.clone(),
                    module:  context.device().create_shader_module(desc),
                }),
        })
}

pub fn from_wgsl(context: &Context, label: Option<&str>, source: &str) -> Shader
{
    let desc = wgpu::ShaderModuleDescriptor
    {
        label,
        source: wgpu::ShaderSource::Wgsl(source.into()),
    };

    Shader
    {
        inner: Arc::new(ShaderInner
            {
                context: context.clone(),
                module:  context.device().create_shader_module(desc),
            }),
    }
}
