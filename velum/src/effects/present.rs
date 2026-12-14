// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Présentation d’une texture par une passe de rendu.
//!
//! La destination et le format du pipeline doivent correspondre. La soumission
//! et la présentation de la surface restent gérées par la frame.

use crate::backend::{
    self,
    bindings::{self, BindingSet, BindingResource},
    pass::PassError,
    pipeline::{self, PipelineId},
    target::RenderTargetId,
};
use crate::core::OwnedResource;

pub struct PresentEffect
{
    pub pipeline: OwnedResource<PipelineId>,
    pub source:   BindingSet,
}
impl PresentEffect
{
    pub fn new(source: RenderTargetId, format: wgpu::TextureFormat) -> Self
    {
        let sampler      = backend::sampler::filtering(
            &backend::context::context(None),
            "Scene sampler",
        )
            .expect("Impossible de créer le sampler Scene");


        let scene_bindings = bindings::create(&backend::context::context(None), 0,
            vec![
                (0, BindingResource::TargetReference(source)),
                (1, BindingResource::Sampler(sampler.as_raw().clone())),
            ],
        )
            .expect("Impossible de créer les bindings de la scène");

        let present_shader = backend::try_shader(
            None,
            "Present",
            include_str!("../../assets/shaders/present.wgsl"),
        )
            .unwrap();

        let present_pipeline = crate::pipeline_context! {
            shader: present_shader,
            format: format,
            bindings: [],
            schema: backend::BindingSchema { groups: vec![
                backend::bindings::sampled_texture_group(0, wgpu::TextureViewDimension::D2),

            ] },
            targets: vec![Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        };

        Self
        {
            pipeline: present_pipeline,
            source:   scene_bindings,
        }
    }
}
crate::define_render_operation! {
    Present {
        pipeline: PipelineId,
        source: BindingSet,
    }

    execute(this, pass, _frame) {
        let context = pipeline::get(this.pipeline)
            .ok_or(PassError::MissingPipeline)?;

        pipeline::bind_with(&context, &[this.source.clone().into()], pass)?;
        crate::backend::metrics::draw();
        crate::backend::report::record_instances(1);
        pass.draw(0..3, 0..1);

        Ok(())
    }
}
