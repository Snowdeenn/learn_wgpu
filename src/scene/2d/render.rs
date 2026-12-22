use velum::standard;
use super::resources::*;
use crate::scene::resources::FrameTimings;
use crate::{
    api::{SceneError, scene::Scene},
    backend::{self, RenderPhase, Sprite, text},
    camera::Camera2D,
    core::Resources,
    particle,
};
use std::time::Instant;

use crate::backend::{pass::PassError, renderer::Frame};

use crate::api::Velum;

crate::define_render_operation! {
    Scene {
        mode: crate::api::scene::RenderDataId<ScenePipeline>,
        materials: SceneMaterials,
        geometry: std::sync::Arc<backend::Geometry>,
        instances: crate::api::scene::RenderDataId<InstanceData>,
        phase: RenderPhase,
        mesh_uploader: SceneUploader<standard::mesh::MeshInstance>,
        sprite_uploader: SceneUploader<standard::sprite::SpriteInstance>,
        array_uploader: SceneUploader<standard::sprite_array::SpriteArrayInstance>,
    }

    execute(this, pass, frame) {
        let mode = *frame.require(this.mode)?;
        let instances = frame.require(this.instances)?;
        this.phase.clear();
        match mode {
            ScenePipeline::Mesh => backend::instances::submit_with(
                &mut this.mesh_uploader, instances, &mut this.phase, |instance| {
                    let mut object = backend::RenderObject::new(instance.geometry.clone(), this.materials.mesh.clone());
                    object.sort_key.depth = backend::InstanceSource::gpu_data(instance).depth;
                    Ok(object)
                },
            )?,
            ScenePipeline::Texture => {
                // Keep source order across texture kinds; all resolution and uploads use backend primitives.
                let is_array = |instance: &super::instance::Dummy| matches!(
                    instance.sprite, Sprite::Array { .. } | Sprite::Animated { .. });
                let describe = |instance: &super::instance::Dummy| {
                    let texture = match &instance.sprite {
                        Sprite::Separate { texture, .. } | Sprite::Array { texture, .. }
                        | Sprite::Animated { texture, .. } | Sprite::Atlas { texture, .. } => texture,
                    };
                    let material = this.materials.sprites.get(texture).cloned().ok_or_else(||
                        backend::RenderError::new("scene sprite", "missing material"))?;
                    let mut object = backend::RenderObject::new(this.geometry.clone(), material);
                    object.sort_key.depth = backend::InstanceSource::gpu_data(instance).depth;
                    Ok(object)
                };
                for run in instances.chunk_by(|a, b| is_array(a) == is_array(b)) {
                    if is_array(&run[0]) {
                        let sources = run.iter().map(|instance| backend::instances::resolve(
                            super::instance::ArrayDummy(instance),
                            |source| backend::sprite::resolve_sprite(&source.0.sprite)));
                        let prepared = backend::instances::try_prepare_with_iter(&mut this.array_uploader,
                            sources, |source| describe(source.source().0))?;
                        backend::instances::submit_prepared(prepared, &mut this.phase);
                    } else {
                        backend::sprite::submit_sprites(&mut this.sprite_uploader, run,
                            &mut this.phase, describe)?;
                    }
                }
            },
        }
        this.phase.execute(pass)?;
        Ok(())
    }
}

crate::define_render_operation! {
    Particle {
        system: crate::api::scene::RenderDataId<particle::ParticleSystem>,
        phase: RenderPhase,
    }

    execute(this, pass, frame) {
        let system = frame.require_mut(this.system)?;
        this.phase.clear();
        let mut result = Ok(());
        particle::for_each_prepared_effect(system, |output| {
            if result.is_ok() {
                result = output.submit(&mut this.phase);
            }
        });
        result?;
        this.phase.execute(pass)?;
        Ok(())
    }
}

crate::define_render_operation! {
    SceneText {
        batch: text::TextBatch,
    }
    execute(this, pass, _frame) {
        text::draw(&this.batch, pass)?;
        Ok(())
    }
}

pub fn prepare_text(encoder: &mut backend::encoder::CommandEncoder, resources: &Resources, resolution: [u32; 2], scale_factor: f32,) -> Result<(), text::TextError>
{
    let camera             = resources.read_resource::<Camera2D>();
    let rendering          = resources.read_resource::<SceneRendering>();
    let velum              = resources.read_resource::<Velum>();
    let Scene { data, .. } = &*velum.scene(rendering.scene).unwrap();
    text::prepare(
        encoder.retention_mut(),
        &rendering.text_batch,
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
    {
        let rendering = resources.read_resource::<SceneRendering>();
        let mut velum = resources.write_resource::<Velum>();
        let scene = velum.scene_mut(rendering.scene).unwrap();
        particle::prepare_effects(scene.data.get_mut(rendering.particles).unwrap());
    }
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
