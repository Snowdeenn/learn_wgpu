// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Flou séparable horizontal puis vertical.
//!
//! Connecter l’entrée source, planifier l’effet et conserver ses ressources.
//! Le planning doit exécuter les deux directions dans l’ordre prévu.

use super::{EffectError, EffectInputDesc, EffectInputKind, RenderEffect};
use crate::backend::{
    self,
    bindings::{self, BindingSet, BindingResource},
    pass::{self, PassList},
    pipeline::{self, RenderPipeline},
    target::{self, RenderTarget},
};
use crate::backend::{
    buffer::{self, Buffer, Uniform},
    target::{RenderTargetDescriptor, TargetSize},
};

pub const MAX_BLUR_RADIUS: usize = 16;

#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
pub(crate) use gpu_tests::gpu_regression;

#[derive(Clone, Copy, PartialEq)]
pub struct BlurSettings
{
    pub spacing:   f32,
    pub radius:    u32,
    pub sigma:     f32,
    pub manual:    bool,
    pub normalize: bool,
    pub weights:   [f32; MAX_BLUR_RADIUS + 1],
}

impl Default for BlurSettings
{
    fn default() -> Self
    {
        let mut settings = Self
        {
            spacing:   1.0,
            radius:    2,
            sigma:     1.0,
            manual:    false,
            normalize: true,
            weights:   [0.0; MAX_BLUR_RADIUS + 1],
        };
        settings.generate_gaussian();
        settings
    }
}

impl BlurSettings
{
    pub fn generate_gaussian(&mut self)
    {
        let sigma = self.sigma.max(0.05);
        for (distance, weight) in self.weights.iter_mut().enumerate()
        {
            *weight = (-(distance as f32).powi(2) / (2.0 * sigma * sigma)).exp();
        }
    }

    pub fn params(&self, direction: [f32; 2]) -> BlurParams
    {
        let radius      = (self.radius as usize).min(MAX_BLUR_RADIUS);
        let mut weights = [[0.0; 4]; MAX_BLUR_RADIUS + 1];
        for (distance, weight) in weights.iter_mut().enumerate().take(radius + 1)
        {
            weight[0] = if self.manual
            {
                self.weights[distance].max(0.0)
            }
            else
            {
                (-(distance as f32).powi(2) / (2.0 * self.sigma.max(0.05).powi(2))).exp()
            };
        }
        let sum = weights[0][0]
                  + 2.0
                  * weights[1..=radius]
                      .iter()
                      .map(|w| w[0])
                      .sum::<f32>();
        if sum <= f32::EPSILON
        {
            weights[0][0] = 1.0;
        }
        else if self.normalize
        {
            for weight in &mut weights
            {
                weight[0] /= sum;
            }
        }
        BlurParams
        {
            direction,
            spacing: self.spacing,
            radius:  radius as u32,
            weights,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BlurParams {
    pub direction: [f32; 2],
    pub spacing: f32,
    pub radius: u32,
    // vec4 stride keeps the uniform array compatible with WGSL alignment.
    pub weights: [[f32; 4]; MAX_BLUR_RADIUS + 1],
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn explicit_context_and_owned_inputs_do_not_need_a_registry()
    {
        let (device, queue) = wgpu::Device::noop(&Default::default());
        let context         = backend::context::from_raw(device, queue);
        let mut blur        = BlurEffect::new(&context, wgpu::TextureFormat::Rgba8Unorm, [4, 4]);
        let source = target::create_target(&context, &RenderTargetDescriptor
            {
                label: "Owned source",
                size: TargetSize::Fixed
                {
                    width:  4,
                    height: 4
                },
                format:       wgpu::TextureFormat::Rgba8Unorm,
                usage:        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                sample_count: 1,
            })
            .unwrap();
        let weak = source.downgrade();
        blur.set_input(BlurEffect::SOURCE, source).unwrap();
        drop(context);
        assert!(weak.upgrade().is_some());
        blur.prepare().unwrap();
        let (device, queue) = wgpu::Device::noop(&Default::default());
        let foreign         = backend::context::from_raw(device, queue);
        let invalid         = target::create_target(&foreign, &weak.upgrade().unwrap().descriptor()).unwrap();
        assert!(matches!(blur.set_input(BlurEffect::SOURCE, invalid), Err(EffectError::IncompatibleInput { .. })));
        blur.prepare().unwrap();
        // Rejected input leaves the previous connection intact.
        drop(blur);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn normalized_kernel_preserves_constant_colors_for_every_radius()
    {
        for radius in 0..=MAX_BLUR_RADIUS as u32
        {
            let settings = BlurSettings
            {
                radius,
                ..Default::default()
            };
            let params = settings.params([1.0, 0.0]);
            let sum = params.weights[0][0]
                      + 2.0
                      * params.weights[1..=radius as usize]
                          .iter()
                          .map(|w| w[0])
                          .sum::<f32>();
            assert!((sum - 1.0).abs() < 0.00001);
        }
    }

    #[test]
    fn zero_manual_weights_fall_back_to_identity()
    {
        let settings = BlurSettings
        {
            manual:  true,
            weights: [0.0; MAX_BLUR_RADIUS + 1],
            ..Default::default()
        };
        let params = settings.params([0.0, 1.0]);
        assert_eq!(params.weights[0][0], 1.0);
        assert!(params.weights[1..].iter().all(|w| w[0] == 0.0));
    }
}

pub struct BlurEffect
{
    pub target_a:         RenderTarget,
    pub target_b:         RenderTarget,
    pub pipeline:         RenderPipeline,
    pub source_a:         BindingSet,
    pub source_b:         BindingSet,
    pub vertical_group:   BindingSet,
    pub horizontal_group: BindingSet,
    pub settings:         BlurSettings,
    prev_settings:        BlurSettings,
    vertical_params:      Buffer<BlurParams, Uniform>,
    horizontal_params:    Buffer<BlurParams, Uniform>,
    passes:               PassList,
    input:                Option<RenderTarget>,
    input_dirty:          bool,
    sampler:              wgpu::Sampler,
}
impl BlurEffect
{
    pub const SOURCE: &'static str = "source";
    const INPUTS: [EffectInputDesc; 1] = [EffectInputDesc
    {
        name:     Self::SOURCE,
        required: true,
        kind:     EffectInputKind::Color,
    }];
    pub fn new(context: &backend::context::Context, format: wgpu::TextureFormat, resolution: [u32; 2]) -> Self
    {
        let blur_target_a = target::create_target(context, &RenderTargetDescriptor
            {
                label: "Blur A",
                size: TargetSize::Window
                {
                    width:  resolution[0],
                    height: resolution[1],
                },
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                       | wgpu::TextureUsages::RENDER_ATTACHMENT
                       | wgpu::TextureUsages::COPY_SRC,
                sample_count: 1,
                // jsp combien et ce que ça modifie
            })
            .expect("Invalid render target");

        let blur_target_b = target::create_target(context, &RenderTargetDescriptor
            {
                label: "Blur B",
                size: TargetSize::Window
                {
                    width:  resolution[0],
                    height: resolution[1],
                },
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                       | wgpu::TextureUsages::RENDER_ATTACHMENT
                       | wgpu::TextureUsages::COPY_SRC,
                sample_count: 1,
                // jsp combien et ce que ça modifie
            })
            .expect("Invalid render target");

        let blur_sampler = backend::sampler::filtering(
            context,
            "Blur sampler",
        )
            .expect("Impossible de créer le sampler Blur");



        let allocator       = crate::backend::buffer::BufferAllocator::new(context);
        let vertical_unif   = buffer::uniform::<BlurParams>(&allocator, 1).unwrap();
        let horizontal_unif = buffer::uniform::<BlurParams>(&allocator, 1).unwrap();

        let blur_settings = BlurSettings::default();
        backend::write(&horizontal_unif, 0, &[blur_settings.params([1.0, 0.0])]);
        backend::write(&vertical_unif, 0, &[blur_settings.params([0.0, 1.0])]);

        let vertical_group = bindings::create(context, 1,
            vec![(0, BindingResource::buffer(backend::BufferRegion::from_buffer(&vertical_unif).unwrap()))],
        )
            .unwrap();

        let horizontal_group = bindings::create(context, 1,
            vec![(0, BindingResource::buffer(backend::BufferRegion::from_buffer(&horizontal_unif).unwrap()))],
        )
            .unwrap();

        let blur_shader = backend::shader::from_wgsl(context, Some("Blur shader"),
            include_str!("../../assets/shaders/blur.wgsl"),
        )
            .unwrap();

        let blur_pipeline = crate::pipeline_context! {
            shader: blur_shader,
            format: format,
            bindings: [],
            schema: backend::BindingSchema { groups: vec![
                backend::bindings::sampled_texture_group(0, wgpu::TextureViewDimension::D2),
                backend::GroupSchema { index: 1, entries: vec![backend::bindings::buffer_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform, 0, false)] },
            ] }.into(),
            targets: vec![Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        };

        let blur_binding_a = bindings::create(context, 0,
            vec![
                (0, BindingResource::Target(blur_target_a.clone())),
                (1, BindingResource::Sampler(blur_sampler.as_raw().clone())),
            ],
        )
            .unwrap();

        let blur_binding_b = bindings::create(context, 0,
            vec![
                (0, BindingResource::Target(blur_target_b.clone())),
                (1, BindingResource::Sampler(blur_sampler.as_raw().clone())),
            ],
        )
            .unwrap();

        let mut passes = PassList::new();
        passes.insert(pass::render(
                Some("Blur horizontal"),
                blur_target_b.clone(),
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                BlurHorizontalOperation
                {
                    pipeline:  blur_pipeline.clone(),
                    source:    blur_binding_a.clone(),
                    direction: horizontal_group.clone(),
                },
            ));
        passes.insert(pass::render(
                Some("Blur vertical"),
                blur_target_a.clone(),
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                BlurVerticalOperation
                {
                    pipeline:  blur_pipeline.clone(),
                    source:    blur_binding_b.clone(),
                    direction: vertical_group.clone(),
                },
            ));

        Self
        {
            target_a: blur_target_a,
            target_b: blur_target_b,
            pipeline: blur_pipeline,
            source_a: blur_binding_a,
            source_b: blur_binding_b,
            vertical_group,
            horizontal_group,
            settings:          blur_settings,
            prev_settings:     blur_settings,
            vertical_params:   vertical_unif,
            horizontal_params: horizontal_unif,
            passes,
            input:       None,
            input_dirty: false,
            sampler:     blur_sampler.as_raw().clone(),
        }
    }
    fn prepare_settings(&mut self)
    {
        if self.settings == self.prev_settings
        {
            return;
        }

        let vertical = self.settings.params([0.0, 1.0]);
        let horizontal = BlurParams
        {
            direction: [1.0, 0.0],
            ..vertical
        };

        self.prev_settings = self.settings;

        backend::write(&self.vertical_params, 0, &[vertical]);
        backend::write(&self.horizontal_params, 0, &[horizontal]);
    }
}

impl RenderEffect for BlurEffect
{
    fn inputs(&self) -> &[EffectInputDesc]
    {
        &Self::INPUTS
    }

    fn set_input(&mut self, name: &str, target: RenderTarget) -> Result<(), EffectError>
    {
        if name != Self::SOURCE
        {
            return Err(EffectError::UnknownInput(name.to_owned()));
        }
        self.validate_input(&target)?;
        if !self.input.as_ref().is_some_and(|input| input.same_target(&target))
        {
            self.input       = Some(target);
            self.input_dirty = true;
        }
        Ok(())
    }

    fn prepare(&mut self) -> Result<(), EffectError>
    {
        let input = self
            .input
            .clone()
            .ok_or_else(|| EffectError::MissingInput(Self::SOURCE.to_owned()))?;
        self.validate_input(&input)?;
        if self.input_dirty
        {
            self
                .source_a
                .replace_entries(
                vec![
                    (0, BindingResource::Target(input.clone())),
                    (1, BindingResource::Sampler(self.sampler.clone())),
                ],
            )
                .map_err(|error| EffectError::IncompatibleInput
                {
                    name:   Self::SOURCE.to_owned(),
                    reason: error.to_string(),
                })?;
            self.input_dirty = false;
        }
        self.prepare_settings();
        Ok(())
    }

    fn output(&self) -> RenderTarget
    {
        self.target_a.clone()
    }
    fn bypass_input(&self) -> Option<&str>
    {
        Some(Self::SOURCE)
    }
    fn passes(&self) -> &PassList
    {
        &self.passes
    }
    fn passes_mut(&mut self) -> &mut PassList
    {
        &mut self.passes
    }
}

impl BlurEffect
{
    fn validate_input(&self, input: &RenderTarget) -> Result<(), EffectError>
    {
        let incompatible = |reason: &str| EffectError::IncompatibleInput
        {
            name:   Self::SOURCE.to_owned(),
            reason: reason.to_owned(),
        };
        if input.same_target(&self.target_a)
            || input.same_target(&self.target_b)
        {
            return Err(incompatible(
                    "Source must be distinct from both private blur targets",
                ));
        }
        if !input.context().same_device(self.target_a.context())
        {
            return Err(incompatible("Source belongs to another device"));
        }
        let source         = input;
        let source_texture = source.texture();
        let texture        = source_texture.as_raw();
        if texture.dimension()                 != wgpu::TextureDimension::D2
            || texture.depth_or_array_layers() != 1
            || texture.sample_count()          != 1
            || !texture
                .usage()
                .contains(wgpu::TextureUsages::TEXTURE_BINDING)
            || texture.format().sample_type(None, None)
                != Some(wgpu::TextureSampleType::Float
            {
                filterable: true
            })
        {
            return Err(incompatible(
                    "Source must be a filterable, single-sample 2D color texture with TEXTURE_BINDING usage",
                ));
        }
        for output in [&self.target_a, &self.target_b]
        {
            if source.size() != output.size()
            {
                return Err(incompatible(
                        "Source and blur targets must have matching dimensions",
                    ));
            }
        }
        Ok(())
    }
}
crate::define_render_operation! {
    BlurVertical {
        pipeline: RenderPipeline,
        source: BindingSet,
        direction: BindingSet,
    }

    execute(this, pass, _frame) {

        pipeline::bind(&this.pipeline, &[this.source.clone().into(), this.direction.clone().into()], pass)?;
        pass.draw(0..3, 0..1);

        Ok(())
    }
}

crate::define_render_operation! {
    BlurHorizontal {
        pipeline: RenderPipeline,
        source: BindingSet,
        direction: BindingSet,
    }

    execute(this, pass, _frame) {

        pipeline::bind(&this.pipeline, &[this.source.clone().into(), this.direction.clone().into()], pass)?;
        pass.draw(0..3, 0..1);

        Ok(())
    }
}
