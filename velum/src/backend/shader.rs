// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::context;

pub fn load_shader(label: Option<&str>, path: &str) -> Result<wgpu::ShaderModule, std::io::Error>
{
    let source = std::fs::read_to_string(path)?;
    let desc = wgpu::ShaderModuleDescriptor
    {
        label,
        source: wgpu::ShaderSource::Wgsl(source.into()),
    };

    Ok(context::device(None).create_shader_module(desc))
}
