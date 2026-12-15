use super::resources::*;
use crate::scene::resources::FrameTimings;
use crate::{
    api::{SceneError, scene::Scene},
    backend::{self, RenderPhase, Sprite, SpriteInstance, shape, standard, text},
    camera::Camera2D,
    core::Resources,
    particle,
};
use std::time::Instant;

use crate::backend::{pass::PassError, pipeline, renderer::Frame};

use crate::api::Velum;

crate::define_render_operation! {
    Scene {
        mode: crate::api::scene::RenderDataId<ScenePipeline>,
        materials: SceneMaterials,
        geometry: std::sync::Arc<backend::Geometry>,
        instances: crate::api::scene::RenderDataId<InstanceData>,
        phase: RenderPhase,
    }

    execute(this, pass, frame) {
        let mode = *frame.require(this.mode)?;
        let instances = frame.require(this.instances)?;
        this.phase.clear();
        let binding = standard::Slots::default().instance_binding();
        match mode {
            ScenePipeline::Mesh => standard::submit_shapes(
                instances, this.materials.mesh.clone(), binding, &mut this.phase,
            )?,
            ScenePipeline::Texture => standard::submit_sprites(
                instances, this.geometry.clone(), binding, &mut this.phase,
                |sprite| {
                    let texture = match sprite {
                        Sprite::Separate { texture, .. }
                        | Sprite::Array { texture, .. }
                        | Sprite::Animated { texture, .. }
                        | Sprite::Atlas { texture, .. } => texture,
                    };
                    this.materials.sprites.get(texture).cloned().ok_or_else(||
                        backend::RenderError::new("scene sprite", "missing material"))
                },
            )?,
        }
        this.phase.execute(pass)?;
        Ok(())
    }
}

crate::define_render_operation! {
    Particle {
        pipelines: ScenePipelines,
        geometry: std::sync::Arc<backend::Geometry>,
    }

    execute(this, pass, _frame) {
        let mesh = &this.pipelines.mesh;
        let texture = &this.pipelines.texture;
        let texture_array = &this.pipelines.texture_array;
        bind_particle_pipeline(mesh, &this.pipelines.camera, pass)?;

        let mut draw_result = Ok(());
        particle::for_each_prepared_effect(|instances| {
            if draw_result.is_ok() {
                draw_result = shape::draw_all(instances.shape(), pass);
            }
        });
        draw_result?;
        let geometry = &this.geometry;
        for vertex in &geometry.vertices {
            let (buffer, range) = vertex.region.raw_region();
            pass.set_vertex_buffer(vertex.slot, buffer.slice(range));
        }
        if let Some(index) = &geometry.indices {
            let (buffer, range) = index.region.raw_region();
            pass.set_index_buffer(buffer.slice(range), index.format);
        }
        let mut draw_result = Ok(());
        particle::for_each_prepared_effect(|instances| {
            if draw_result.is_ok() {
                draw_result = draw_sprites(texture, texture_array, &this.pipelines.camera, pass, instances.sprite());
            }
        });
        draw_result?;
        Ok(())
    }
}

crate::define_render_operation! {
    SceneText {
        batch: text::TextBatchId,
    }
    execute(this, pass, _frame) {
        text::draw(this.batch, pass)?;
        Ok(())
    }
}

pub fn prepare_text(resources: &Resources, resolution: [u32; 2], scale_factor: f32,) -> Result<(), text::TextError>
{
    let camera             = resources.read_resource::<Camera2D>();
    let rendering          = resources.read_resource::<SceneRendering>();
    let velum              = resources.read_resource::<Velum>();
    let Scene { data, .. } = &*velum.scene(rendering.scene).unwrap();
    text::prepare(
        rendering.text_batch,
        data
            .get(rendering.texts)
            .expect("Textes de la scène introuvables"),
        &text::TextView
        {
            resolution,
            scale_factor,
            camera: &camera,
        },
    )
}

pub fn render(resources: &Resources, frame: &mut Frame<'_>) -> Result<(), SceneError>
{
    // Prepare before encoding so the two timings do not overlap.
    let start = Instant::now();
    particle::prepare_registered_effects();
    let elapsed = start.elapsed();
    resources
        .write_resource::<FrameTimings>()
        .preparation
        .record(elapsed);

    let mode               = *resources.read_resource::<ScenePipeline>();
    let rendering          = resources.read_resource::<SceneRendering>();
    let mut velum          = resources.write_resource::<Velum>();
    let Scene { data, .. } = &mut *velum.scene_mut(rendering.scene).unwrap();
    let mode_id            = rendering.mode;
    *data.get_mut(mode_id).unwrap() = mode;

    // This local composition pass is outside the effect graph: reconnect its
    // sampled source explicitly when the blur switches to its bypass input.
    let output = velum
        .scene(rendering.scene)
        .unwrap()
        .renderer
        .resolve_source(crate::api::scene_renderer::EffectSource::Output(
            rendering.blur,
        ))
        .map_err(PassError::Schedule)?;
    velum
        .scene_mut(rendering.scene)
        .unwrap()
        .data
        .require_mut(rendering.composition)
        .map_err(PassError::from)?
        .set_source(output)
        .map_err(PassError::from)?;

    let start   = Instant::now();
    let result  = velum.render(frame);
    let elapsed = start.elapsed();

    resources
        .write_resource::<FrameTimings>()
        .render_encoding
        .record(elapsed);

    result
}

fn draw_sprites<T: SpriteInstance>(
    texture: &backend::pipeline::RenderPipeline,
    texture_array: &backend::pipeline::RenderPipeline,
    camera: &backend::BindingSet,
    pass: &mut wgpu::RenderPass<'_>,
    instances: &mut [T],
) -> Result<(), PassError>
{
    let end = instances.len() as u32;

    for batch in backend::batch(instances, 0..end)
    {
        match instances[batch.range.start as usize].sprite()
        {
            Sprite::Separate { .. } | Sprite::Atlas { .. } =>
            {
                bind_particle_pipeline(texture, camera, pass)?;
            }
            Sprite::Array { .. } | Sprite::Animated { .. } =>
            {
                bind_particle_pipeline(texture_array, camera, pass)?;
            }
        }

        backend::draw(instances, &batch, pass)?;
    }
    Ok(())
}

fn bind_particle_pipeline(
    pipeline: &backend::pipeline::RenderPipeline,
    camera: &backend::BindingSet,
    pass: &mut wgpu::RenderPass<'_>,
) -> Result<(), PassError>
{
    let schema = pipeline.schema().groups.iter().find(|group| group.index == camera.group())
        .ok_or_else(|| backend::RenderError::new("particles", "missing camera schema"))?;
    let group = schema.try_resolve(camera)?;
    pipeline::bind_resolved(pipeline.as_raw(), [(group.index, &group.group, &[][..])], std::iter::empty(), None, pass);
    Ok(())
}
