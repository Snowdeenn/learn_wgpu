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
    bindings::{self, BindingSet, BindingResource},
    pipeline::{self, RenderPipeline},
    target::RenderTarget,
};

pub struct CompositeEffect
{
    pub pipeline: RenderPipeline,
    pub source:   BindingSet,
    input:        RenderTarget,
    sampler:      wgpu::Sampler,
}
impl CompositeEffect
{
    pub fn new(source: RenderTarget, format: wgpu::TextureFormat) -> Self
    {
        let context = source.context().clone();
        let sampler       = backend::sampler::filtering(
            &context,
            "Composition sampler",
        )
            .expect("Impossible de créer le sampler Composition");
        let composition_shader = backend::shader::from_wgsl(&context, Some("Composition shader"),
            include_str!("../../assets/shaders/composition.wgsl"),
        )
            .unwrap();

        let composition = crate::pipeline_context! {
            shader: composition_shader,
            format: format,
            bindings: [],
            schema: backend::BindingSchema { groups: vec![
                backend::bindings::sampled_texture_group(0, wgpu::TextureViewDimension::D2),

            ] }.into(),
            targets: vec![Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
        };

        let composition_binding = bindings::create(&context, 0,
            vec![
                (0, BindingResource::Target(source.clone())),
                (1, BindingResource::Sampler(sampler.as_raw().clone())),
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

    pub fn set_source(&mut self, input: RenderTarget,) -> Result<(), backend::RenderError>
    {
        if input.same_target(&self.input)
        {
            return Ok(());
        }
        self
            .source
            .replace_entries(
            vec![
                (0, BindingResource::Target(input.clone())),
                (1, BindingResource::Sampler(self.sampler.clone())),
            ],
        )?;
        self.input = input;
        Ok(())
    }
}
crate::define_render_operation! {
    Composition {
        pipeline: RenderPipeline,
        source: BindingSet
    }

    execute(this, pass, _frame) {

        pipeline::bind(&this.pipeline, &[this.source.clone().into()], pass)?;
        // Binder ici les paramètres de direction verticale.
        crate::backend::metrics::draw();
        crate::backend::report::record_instances(1);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}
