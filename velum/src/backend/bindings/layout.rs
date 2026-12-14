// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::context::Context;
use super::BindingSchema;

#[derive(Debug)]
pub struct ResolvedLayouts
{
    pub context:  Context,
    pub schema:   BindingSchema,
    pub groups:   Vec<Option<wgpu::BindGroupLayout>>,
    pub pipeline: wgpu::PipelineLayout,
}

impl ResolvedLayouts
{
    pub fn context(&self) -> &Context
    {
        &self.context
    }

    pub fn schema(&self) -> &BindingSchema
    {
        &self.schema
    }

    pub fn pipeline(&self) -> &wgpu::PipelineLayout
    {
        &self.pipeline
    }
}
