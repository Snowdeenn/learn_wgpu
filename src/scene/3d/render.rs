use velum::backend::RenderObject;
use velum::backend::object;
use velum::backend::renderer::Frame;
use velum::core::Resources;

use crate::scene::SceneResult;
velum::define_render_operation! {
    Cube {
        object: RenderObject
    }
    execute(this, pass, _frame) {
        object::draw(&this.object, &[], pass)?;
        Ok(())
    }
}

pub fn render(resource: &Resources, frame: &mut Frame<'_>) -> SceneResult
{
    let mut velum = resource.write_resource::<velum::Velum>();
    let mut scene = resource.write_resource::<super::setup::Scene3dData>();
    let resolution = frame.size_in_pixels();
    if resolution != scene.resolution
    {
        let context = frame.render_parts().0.context().clone();
        let renderer = super::setup::build_renderer(&context, scene.format, resolution, scene.cube.clone())?;
        let entry = velum.scene_mut(scene.scene_id).ok_or("missing 3D scene")?;
        entry.renderer = renderer;
        scene.resolution = resolution;
    }
    drop(scene);

    velum.render(frame)?;
    Ok(())
}
