//! Scène 3D : cube coloré animé, caméra perspective et test de profondeur.

pub mod setup;
pub mod render;
mod grid;
mod light;
mod normals;
mod sphere;
use velum::backend::transform::d3;
use velum::standard::d3::RasterMode;

use velum::{backend::buffer, camera::Camera3dController, core::Input};
use winit::{
    event::{DeviceEvent, MouseButton, MouseScrollDelta, WindowEvent},
    keyboard::PhysicalKey,
};
use velum::backend::InstanceSource;

use super::{AppScene, SceneResult};
use crate::{backend::renderer::Frame, core::Resources, scene::d3::setup::Scene3dData};

/// Scène de démonstration du rendu 3D.
pub struct Scene3D
{
    controller: Camera3dController,
    input:      Input,
}

impl Default for Scene3D
{
    fn default() -> Self
    {
        Self
        {
            controller: Camera3dController::new(5.0),
            input:      Input::new(),
        }
    }
}

impl AppScene for Scene3D
{
    fn initialize(
        &mut self,
        context: &crate::backend::context::Context,
        resources: &mut Resources,
        format: wgpu::TextureFormat,
        resolution: [u32; 2],
    ) -> SceneResult
    {
        let mut velum = velum::Velum::new();
        setup::setup_3d_scene(context, &mut velum, resources, format, resolution)?;
        resources.insert(velum);
        Ok(())
    }

    fn update(&mut self, resources: &Resources, dt: f32, _resolution: [u32; 2])
    {
        let mut scene_data = resources.write_resource::<Scene3dData>();
        let light_pos      = scene_data.light.position();
        self.controller.update(&mut scene_data.cam.cam, &self.input, dt);
        self.input.end_frame();
        scene_data.cam.upload();
        let angle = dt * 1.0;
        d3::rotate_around(&mut scene_data.sphere.instance.transform, light_pos, glam::Quat::from_rotation_y(angle))
            .unwrap();
        buffer::write(&scene_data.sphere.transform_buffer, 0, &[scene_data.sphere.instance.gpu_data()]);
    }

    fn window_event(&mut self, _resources: &Resources, event: &WindowEvent)
    {
        match event
        {
            WindowEvent::KeyboardInput { event, .. } =>
            {
                if let PhysicalKey::Code(key) = event.physical_key
                {
                    if event.state.is_pressed()
                    {
                        self.input.pressed(key);
                    }
                    else
                    {
                        self.input.released(key);
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } =>
            {
                if state.is_pressed()
                {
                    self.input.mouse_pressed(*button);
                }
                else
                {
                    self.input.mouse_release(*button);
                }
            }
            WindowEvent::MouseWheel { delta, .. } =>
            {
                let lines = match delta
                {
                    MouseScrollDelta::LineDelta(_, y)      => *y,
                    MouseScrollDelta::PixelDelta(position) => position.y as f32 / 40.0,
                };
                self.input.add_scroll_delta(lines);
            }
            WindowEvent::Focused(false) => self.input = Input::new(),
            _ =>
            {
            }
        }
    }

    fn device_event(&mut self, event: &DeviceEvent)
    {
        if self.mouse_look_active()
        {
            if let DeviceEvent::MouseMotion { delta } = event
            {
                self.input.add_mouse_delta(delta.0 as f32, delta.1 as f32);
            }
        }
    }

    fn mouse_look_active(&self) -> bool
    {
        self.input.is_mouse_pressed(MouseButton::Right)
    }

    fn deactivate(&mut self, _resources: &Resources)
    {
        self.input = Input::new();
    }

    fn resize(&mut self, resources: &Resources, resolution: [u32; 2])
    {
        if resolution[0]     > 0
            && resolution[1] > 0
        {
            resources.write_resource::<Scene3dData>().cam.cam.aspect = resolution[0] as f32 / resolution[1] as f32;
        }
    }

    fn debug_panel(&mut self, debug: &crate::debug::DebugManager, resources: &Resources)
    {
        let mut scene = resources.write_resource::<setup::Scene3dData>();
        let mut velum = resources.write_resource::<velum::Velum>();
        if let Some(graph) = velum.scene(scene.scene_id).and_then(|s| s.renderer.graph())
        {
            debug
                .create_widget("Render Graph")
                .window()
                .anchor(egui::Align2::RIGHT_TOP, [-10.0, 10.0])
                .size([390.0,480.0])
                .show(|w|
                {
                    w.ui.monospace(format!("{:#?}",graph.stats));
                    w
                        .ui
                        .collapsing("Lifetimes", |ui|
                        {
                            ui.monospace(format!("{:#?}",graph.lifetime.resources));
                        });
                });
        }
        {
            let Some(entry) = velum.scene_mut(scene.scene_id) else
            {
                return
            };
            let Some(mut show_normals) = entry.data.get(scene.normals.enabled).copied() else
            {
                return
            };
            let Some(mode) = entry.data.get_mut(scene.mode) else
            {
                return
            };
            let scene  = &mut *scene;
            let sphere = &mut scene.sphere;
            debug
                .create_widget("3D Controls")
                .window()
                .anchor(egui::Align2::LEFT_TOP, [10.0, 10.0])
                .show(|w|
                {
                    w.ui.label("Rendu des maillages");
                    w
                        .ui
                        .horizontal_wrapped(|ui|
                        {
                            ui.selectable_value(mode, RasterMode::Fill, "Fill");
                            ui.selectable_value(mode, RasterMode::Wireframe, "Wireframe");
                            ui.selectable_value(mode, RasterMode::Overlay, "Fill + Wireframe");
                        });
                    w.ui.separator();
                    w.ui.checkbox(&mut show_normals, "Afficher les normales");
                    if show_normals
                    {
                        let normals      = &mut scene.normals;
                        let mut settings = normals.settings;
                        w.slider("Longueur", &mut settings[3], 0.01..=1.0);
                        let mut color = [settings[0], settings[1], settings[2]];
                        w.ui.color_edit_button_rgb(&mut color);
                        settings[..3].copy_from_slice(&color);
                        if settings != normals.settings
                        {
                            buffer::write(&normals.uniform, 0, &[settings]);
                            normals.settings = settings;
                        }
                    }
                    w.ui.separator();
                    w
                        .ui
                        .add(egui::Slider::new(&mut sphere.division, 0..=sphere::MAX_DIVISION)
                            .text("Subdivisions"));
                    let faces = 20 * 4_u32.pow(u32::from(sphere.division));
                    w.metric("Triangles", faces);
                    w.metric("Sommets", faces / 2 + 2);

                    w
                        .create_widget("Position de la sphère")
                        .header(true)
                        .show(|w|
                        {
                            let mut position = sphere.instance.transform.translation;
                            w.slider("X", &mut position.x, -10.0..=10.0);
                            w.slider("Y", &mut position.y, -10.0..=10.0);
                            w.slider("Z", &mut position.z, -10.0..=10.0);
                            if w.ui.button("Revenir à l’origine").clicked()
                            {
                                position = glam::Vec3::ZERO;
                            }
                            sphere.set_position(position);
                        });
                    w
                        .create_widget("Lumière")
                        .header(true)
                        .show(|w|
                        {
                            let mut settings = scene.light.settings();
                            for (axis, value) in ["X", "Y", "Z"].into_iter().zip(&mut settings.position)
                            {
                                w.slider(axis, value, -10.0..=10.0);
                            }
                            w.slider("Intensité", &mut settings.intensity, 0.0..=10.0);
                            w.slider("Spéculaire", &mut scene.cam.specular_strength, 0.0..=2.0);
                            w.slider("Rayon", &mut settings.radius, 0.1..=50.0);
                            w.ui.color_edit_button_rgb(&mut settings.color);
                            scene.light.update(settings);
                        });
                });
            if let Some(enabled) = entry.data.get_mut(scene.normals.enabled)
            {
                *enabled = show_normals;
            }
        }
    }

    fn render(&mut self, resources: &Resources, frame: &mut Frame<'_>, _scale_factor: f32) -> SceneResult
    {
        super::d3::render::render(resources, frame)?;
        Ok(())
    }
}
