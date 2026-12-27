//! Scene construction and one-frame entry point; the host owns its winit loop.
use velum::backend::{
    pass::{self, PassError, PassTarget, RenderOperation},
    renderer::Renderer,
    target::{self, RenderTargetDescriptor, TargetSize},
};
use velum::effects::{
    RenderEffect,
    blur::BlurEffect,
    composite::{CompositeEffect, CompositionOperation},
};
use velum::{EffectId, EffectSource, RenderData, RenderDataId, Scene, SceneRenderer};

type Error = Box<dyn std::error::Error>;

struct ClearOnly;
impl RenderOperation for ClearOnly
{
    fn execute(&mut self, _: &mut velum::backend::pass::RenderPass<'_>, _: &mut RenderData) -> Result<(), PassError>
    {
        Ok(())
    }
}

pub struct DemoHandles
{
    pub blur:           EffectId,
    pub window_targets: Vec<target::RenderTarget>,
    presenter:          RenderDataId<CompositeEffect>,
}

pub fn build_scene(
    context: &velum::backend::context::Context,
    format: wgpu::TextureFormat,
    resolution: [u32; 2]
) -> Result<(Scene, DemoHandles), Error>
{
    let mut data     = RenderData::new();
    let mut renderer = SceneRenderer::new();
    let source = target::create_target(
        context,
        &RenderTargetDescriptor
        {
            label: "Documentation source",
            size: TargetSize::Window
            {
                width:  resolution[0],
                height: resolution[1],
            },
            format,
            usage:        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            sample_count: 1,
        },
    )?;
    renderer.add_pass(pass::render(
            Some("Scene objects"),
            source.clone(),
            wgpu::LoadOp::Clear(wgpu::Color
                {
                    r: 0.1,
                    g: 0.3,
                    b: 0.6,
                    a: 1.0,
                }),
            ClearOnly,
        ));
    let blur           = BlurEffect::new(context, format, resolution);
    let window_targets = vec![source.clone(), blur.target_a.clone(), blur.target_b.clone()];
    let presenter      = CompositeEffect::new(blur.output(), format);
    let blur_id        = renderer.add_effect(blur);
    renderer.connect(blur_id, BlurEffect::SOURCE, EffectSource::Target(source.clone()))?;
    renderer.append_effect(blur_id)?;
    renderer.add_pass(pass::render(
            Some("Present"),
            PassTarget::Surface,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            CompositionOperation
            {
                pipeline: presenter.pipeline.clone(),
                source:   presenter.source.clone(),
            },
        ));
    data.insert(source);
    let presenter = data.insert(presenter);
    Ok((
        Scene
        {
            renderer,
            data
        },
        DemoHandles
        {
            window_targets,
            blur: blur_id,
            presenter,
        },
    ))
}

/// Call on redraw after updating app data. Errors abandon the acquired frame.
pub fn draw_frame(
    gpu: &Renderer,
    window: &winit::window::Window,
    scene: &mut Scene,
    handles: &DemoHandles,
) -> Result<(), Error>
{
    let size = window.inner_size();
    if size.width      == 0
        || size.height == 0
    {
        return Ok(());
    }
    for target in &handles.window_targets
    {
        target::resize(target, size.width, size.height)?;
    }
    // A local final pass is not an effect-graph consumer: follow bypass explicitly.
    let output = scene.renderer.resolve_source(EffectSource::Output(handles.blur))?;
    scene.data.require_mut(handles.presenter)?.set_source(output)?;
    let acquired = gpu
        .begin_frame(window)
        .map_err(|error| std::io::Error::other(error.to_owned()))?;
    if let Some(mut frame) = acquired
    {
        scene.renderer.execute(&mut frame, &mut scene.data)?;
        frame.finish(false);
    }
    Ok(())
}
