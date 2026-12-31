use velum::backend::renderer::Frame;
use velum::core::Resources;
use crate::scene::SceneResult;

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
        entry.renderer.resize_graph(resolution, || scene.build_3d_graph())?;

        scene.resolution = resolution;
    }
    drop(scene);

    velum.render(frame)?;
    Ok(())
}
