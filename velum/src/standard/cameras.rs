// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::{BindingSet, BindingResource, RenderError, RenderResult, context::Context};
/// Two camera bindings at application-selected locations. Screen coordinates are logical
/// pixels, top-left origin, matching `TextSpace::Screen`; world coordinates are unchanged.
pub struct Cameras
{
    world:
        crate::backend::buffer::Buffer<math::Mat4, crate::backend::buffer::Uniform>,
    screen:
        crate::backend::buffer::Buffer<math::Mat4, crate::backend::buffer::Uniform>,
    pub world_bindings:  BindingSet,
    pub screen_bindings: BindingSet,
}
impl Cameras
{
    pub fn new(context: &Context, location: (u32, u32)) -> RenderResult<Self>
    {
        use crate::backend::buffer;
        let allocator = buffer::BufferAllocator::new(context);
        let world = buffer::allocate_in::<math::Mat4, buffer::Uniform>(&allocator, 1)
            .map_err(|e| RenderError::new("world camera", e.to_string()))?;
        let screen = buffer::allocate_in::<math::Mat4, buffer::Uniform>(&allocator, 1)
            .map_err(|e| RenderError::new("screen camera", e.to_string()))?;
        let bindings = |buffer|
        {
            crate::backend::bindings::create(context, location.0, vec![(
                    location.1,
                    BindingResource::buffer(crate::backend::BufferRegion::from_buffer(&buffer)?),
                )])
        };
        let world_bindings  = bindings(world.clone())?;
        let screen_bindings = bindings(screen.clone())?;
        Ok(Self
            {
                world,
                screen,
                world_bindings,
                screen_bindings,
            })
    }
    pub fn update(&self, camera: &crate::camera::Camera2D, physical: [u32; 2], dpi: f32,) -> RenderResult<()>
    {
        if physical.contains(&0)
            || !dpi.is_finite()
            || dpi <= 0.0
            || !camera.pos().x.is_finite()
            || !camera.pos().y.is_finite()
        {
            return Err(RenderError::new("cameras", "invalid resolution or DPI"));
        }
        let world = camera.get_view_proj(physical[0] as f32, physical[1] as f32);
        let screen = math::Mat4::orthographic_wgpu(
            0.0,
            physical[0] as f32 / dpi,
            physical[1] as f32 / dpi,
            0.0,
            -1.0,
            1.0,
        );
        crate::backend::buffer::write(&self.world, 0, &[world]);
        crate::backend::buffer::write(&self.screen, 0, &[screen]);
        Ok(())
    }
}
