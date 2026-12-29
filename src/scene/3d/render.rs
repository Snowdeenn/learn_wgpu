use velum::backend::RenderObject;
use velum::backend::object;
use velum::backend::renderer::Frame;
use velum::core::Resources;

use crate::scene::SceneResult;
velum::define_render_operation! {
    Mesh {
        grid:   RenderObject,
        sphere: velum::api::scene::RenderDataId<RenderObject>,
    }
    execute(this, pass, frame) {
        object::draw(&this.grid, &[], pass)?;
        object::draw(frame.require(this.sphere)?, &[], pass)?;
        Ok(())
    }
}

pub fn render(resource: &Resources, frame: &mut Frame<'_>) -> SceneResult
{
    let mut velum  = resource.write_resource::<velum::Velum>();
    let mut scene  = resource.write_resource::<super::setup::Scene3dData>();
    let resolution = frame.size_in_pixels();
    if resolution.contains(&0)
    {
        return Ok(());
    }
    let entry = velum.scene_mut(scene.scene_id).ok_or("missing 3D scene")?;
    if scene.sphere.needs_update()
    {
        let sphere = entry.data.require_mut(scene.sphere_obj)?;
        scene.sphere.update_geometry(sphere)?;
    }

    if resolution != scene.resolution
    {
        entry.renderer.resize_graph(resolution, || scene.build_graph())?;

        scene.resolution = resolution;
    }
    drop(scene);

    velum.render(frame)?;
    Ok(())
}
