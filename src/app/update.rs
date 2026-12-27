use super::App;
use crate::scene::resources::Fps;
use std::time::Instant;

impl App
{
    pub(super) fn update(&mut self)
    {
        let Some(window) = self.window.as_ref() else
        {
            return;
        };
        let now = Instant::now();
        let frame_dt = self
            .last_frame
            .replace(now)
            .map_or(0.0, |last| now.duration_since(last).as_secs_f32());
        let slot = self.scenes.active_mut();
        if frame_dt > 0.0
        {
            let current_fps = 1.0 / frame_dt;
            let mut fps     = slot.resources.write_resource::<Fps>();
            fps.0 = if fps.0 > 0.0
            {
                fps.0 + 0.1 * (current_fps - fps.0)
            }
            else
            {
                current_fps
            };
        }
        let size = window.inner_size();
        let update = || slot
            .scene
            .update(
            &slot.resources,
            frame_dt.min(0.1),
            [size.width.max(1), size.height.max(1)],
        );
        #[cfg(feature = "profiling")]
        if let Some(renderer) = self.renderer.as_ref()
        {
            crate::profiling::with_session(renderer.context(), update);
        }
        else
        {
            let mut update = update;
            update();
        }
        #[cfg(not(feature = "profiling"))]
        {
            let mut update = update;
            update();
        }
        window.request_redraw();
    }
}
