use super::resources::*;
use crate::scene::resources::FrameTimings;
use crate::{
    api::{SceneError, scene::Scene},
    backend::{self, RenderPhase, Sprite, standard, text},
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
    }

    execute(this, pass, frame) {
        let mode = *frame.require(this.mode)?;
        let instances = frame.require(this.instances)?;
        this.phase.clear();
        let binding = standard::Slots::default().instance_binding();
        let allocator = crate::backend::buffer::BufferAllocator::new(this.materials.mesh.context());
        let mut instance_uploader = crate::backend::instances::InstanceUploader::<
            _, velum::memory::Elements<velum::validation::Const<1024>>,
        >::new(&allocator);
        match mode {
            ScenePipeline::Mesh => backend::instances::submit_with(
                &mut instance_uploader, instances, &mut this.phase, |instance| {
                    let mut object = backend::RenderObject::new(instance.geometry.clone(), this.materials.mesh.clone());
                    object.sort_key.depth = backend::InstanceSource::gpu_data(instance).depth;
                    Ok(object)
                },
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
