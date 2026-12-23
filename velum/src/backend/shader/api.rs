// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::{path::Path, sync::Arc};

use crate::{backend::{
    context::Context,
    shader::source::{ShaderOrigin, ShaderSource},
}, profile_scope};

use super::handle::{Shader, ShaderInner};
use super::ShaderError;

pub fn create(context: &Context, source: ShaderSource) -> Result<Shader, ShaderError>
{
    let _scope       = profile_scope!("shader.create");
    let capabilities = super::analysis::capabilities(context.device());

    let analysis = super::analysis::analyze(&source.code, capabilities)?;

    let reflection = super::reflection::extract(&analysis)?;

    let descriptor = wgpu::ShaderModuleDescriptor
    {
        label:  source.label.as_deref(),
        source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(analysis.module)),
    };

    let module = context.device().create_shader_module(descriptor);

    Ok(Shader
        {
            inner: Arc::new(ShaderInner
                {
                    context: context.clone(),
                    module,
                    reflection,
                    source,
                }),
        })
}

pub fn from_file(context: &Context, label: Option<&str>, path: impl AsRef<Path>) -> Result<Shader, ShaderError>
{
    let path = path.as_ref().to_path_buf();
    let code = std::fs::read_to_string(&path)?;

    let source = ShaderSource
    {
        label: label.map(String::from),
        code,
        origin: ShaderOrigin::File(path),
    };

    create(context, source)
}

pub fn from_wgsl(context: &Context, label: Option<&str>, source: &str) -> Result<Shader, ShaderError>
{
    let source = ShaderSource
    {
        label:  label.map(String::from),
        code:   source.to_owned(),
        origin: ShaderOrigin::Inline,
    };

    create(context, source)
}
