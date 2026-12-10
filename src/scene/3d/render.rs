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

    velum.render(frame)?;
    Ok(())
}
