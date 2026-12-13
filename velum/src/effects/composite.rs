// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Composition d’une texture source vers une destination de passe.
//!
//! Conserver le propriétaire de l’effet pendant le dessin. Une opération locale
//! utilisant sa source doit être actualisée explicitement si la sortie amont change.

use crate::backend::{
    self,
    binding_set::{self, TextureBinding, TextureBindingSetId},
    pass::PassError,
    pipeline::{self, PipelineId},
    target::{self, RenderTargetId},
};
use crate::core::OwnedResource;

pub struct CompositeEffect
{
    pub pipeline: OwnedResource<PipelineId>,
    pub source:   OwnedResource<TextureBindingSetId>,
    input:        RenderTargetId,
    sampler:      wgpu::Sampler,
}
impl CompositeEffect
{
    pub fn new(source: RenderTargetId, format: wgpu::TextureFormat) -> Self
    {
        let sampler       = backend::sampler::filtering(
            &backend::context::context(None),
            "Composition sampler",
        )
        .expect("Impossible de créer le sampler Composition");
        let source_target = target::get(source).unwrap();
        let present_layout = crate::bind_group_layout! {
            wgpu::ShaderStages::FRAGMENT => source_target.texture(),
            wgpu::ShaderStages::FRAGMENT => sampler,
        };
        let composition_shader = backend::try_shader(
            None,
            "Composition shader",
            include_str!("../../assets/shaders/composition.wgsl"),
        )
            .unwrap();

        let composition = crate::pipeline_context! {
            shader: composition_shader,
            format: format,
            bindings: [],
            schema: backend::BindingSchema { groups: vec![
                backend::bindings::sampled_texture_group(0, wgpu::TextureViewDimension::D2),

            ] },
            targets: vec![Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
        };

        let composition_binding = binding_set::register(
            None,
            &present_layout,
            vec![
                TextureBinding::Texture {
                    binding: 0,
                    target: source,
                },
                TextureBinding::Sampler {
                    binding: 1,
                    sampler: sampler.as_raw().clone(),
                },
            ],
        )
            .unwrap();

        Self
        {
            pipeline: composition,
            source:   composition_binding,
            input:    source,
            sampler:  sampler.as_raw().clone(),
        }
    }

    pub fn set_source(&mut self, input: RenderTargetId,) -> Result<(), binding_set::BindingSetError>
    {
        if input == self.input
        {
            return Ok(());
        }
        binding_set::update(
            self.source.id(),
            vec![
                TextureBinding::Texture {
                    binding: 0,
                    target: input,
                },
                TextureBinding::Sampler {
                    binding: 1,
                    sampler: self.sampler.clone(),
                },
            ],
        )?;
        self.input = input;
        Ok(())
    }
}
crate::define_render_operation! {
    Composition {
        pipeline: PipelineId,
        source: TextureBindingSetId
    }

    execute(this, pass, _frame) {
        let composition = pipeline::get(this.pipeline)
            .ok_or(PassError::MissingPipeline)?;

        let group = binding_set::group(this.source)?;

        backend::bind(&*composition, pass)?;
        pass.set_bind_group(0, &group, &[]);
        // Binder ici les paramètres de direction verticale.
        crate::backend::metrics::draw();
        crate::backend::report::record_instances(1);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}
