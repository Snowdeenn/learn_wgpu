// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::sync::Arc;

use crate::backend::context::Context;

#[derive(Clone)]
pub struct Shader
{
    pub(super) inner: Arc<ShaderInner>,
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

pub(super) struct ShaderInner
{
    pub(super) context: Context,
    pub(super) module:  wgpu::ShaderModule,
}

