use glam::{Mat4, Vec3};
use winit::{event::MouseButton, keyboard::KeyCode};

use crate::core::Input;

pub struct Camera3d
{
    pub eye:    Vec3,
    pub target: Vec3,
    pub up:     Vec3,
    pub aspect: f32,
    pub fovy:   f32,
    pub znear:  f32,
    pub zfar:   f32,
}

impl Camera3d
{
    pub fn build_view_proj(&self) -> Mat4
    {
        let view = Mat4::look_at_rh(self.eye, self.target, self.up);
        let proj = Mat4::perspective_rh(self.fovy, self.aspect, self.znear, self.zfar);
        proj * view
    }
}

pub struct Camera3dController
{
    speed: f32,
    /// Radians par unité de déplacement relatif de souris.

    pub sensitivity: f32,
}

impl Camera3dController
{
    /// Vitesse de déplacement en unités du monde par seconde.

    pub fn new(speed: f32) -> Self
    {
        Self
        {
            speed,
            sensitivity: 0.002
        }
    }

    /// W/S : avant/arrière, A/D : gauche/droite, Espace/Shift : haut/bas.

    /// Déplace également la cible pour conserver la direction du regard.

    pub fn update(&self, cam: &mut Camera3d, input: &Input, dt: f32)
    {
        cam.fovy = (cam.fovy * (-input.scroll_delta() * 0.1).exp()).clamp(10.0_f32.to_radians(), 120.0_f32.to_radians());
        let forward = cam.target - cam.eye;
        if forward.length()    <= f32::EPSILON
            || cam.up.length() <= f32::EPSILON
        {
            return;
        }

        let distance    = forward.length();
        let mut forward = forward.normalize();
        let up          = cam.up.normalize();
        if input.is_mouse_pressed(MouseButton::Right)
        {
            let (dx, dy) = input.mouse_delta();
            if dx     != 0.0
                || dy != 0.0
            {
                // Base orthonormée autour de cam.up, sans angles persistants.
                let reference = if up.y.abs() < 0.99
                {
                    Vec3::new(0.0, 1.0, 0.0)
                }
                else
                {
                    Vec3::new(0.0, 0.0, 1.0)
                };
                let horizontal_x = up.cross(reference).normalize();
                let horizontal_z = horizontal_x.cross(up);
                let yaw = forward.dot(horizontal_x).atan2(forward.dot(horizontal_z))
                          - dx
                          * self.sensitivity;
                let pitch = (forward.dot(up).clamp(-1.0, 1.0).asin()
                             - dy
                             * self.sensitivity)
                    .clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians());
                forward = horizontal_x
                          * (yaw.sin()
                          * pitch.cos())
                          + horizontal_z
                          * (yaw.cos()
                          * pitch.cos())
                          + up
                          * pitch.sin();
                cam.target = cam.eye + forward * distance;
            }
        }
        let right = forward.cross(up);
        if right.length() <= f32::EPSILON
        {
            return;
        }
        let right = right.normalize();

        let axis = |positive, negative|
        {
            input.is_pressed(positive) as u8 as f32 - input.is_pressed(negative) as u8 as f32
        };
        let direction = forward
                        * axis(KeyCode::KeyW, KeyCode::KeyS)
                        + right
                        * axis(KeyCode::KeyD, KeyCode::KeyA)
                        + up
                        * axis(KeyCode::Space, KeyCode::ShiftLeft);

        if direction.length() > f32::EPSILON
        {
            let movement = direction.normalize() * (self.speed * dt);
            cam.eye    = cam.eye + movement;
            cam.target = cam.target + movement;
        }
    }
}


#[cfg(test)]
mod camera_input_tests
{
    use super::*;

    fn camera() -> Camera3d
    {
        Camera3d
        {
            eye:    Vec3::ZERO,
            target: Vec3::new(0.0, 0.0, -1.0),
            up:     Vec3::new(0.0, 1.0, 0.0),
            aspect: 1.0,
            fovy:   45.0_f32.to_radians(),
            znear:  0.1,
            zfar:   100.0,
        }
    }

    #[test]
    fn projection_maps_near_and_far_to_wgpu_depth_range()
    {
        let mut cam = camera();
        cam.eye = Vec3::new(2.0, 3.0, 4.0);
        cam.target = cam.eye + Vec3::X;
        let matrix = cam.build_view_proj();
        for (distance, depth) in [(cam.znear, 0.0), (cam.zfar, 1.0)]
        {
            let ndc = matrix.project_point3(cam.eye + Vec3::X * distance);
            assert!(ndc.abs_diff_eq(Vec3::Z * depth, 0.0001));
        }
    }

    #[test]
    fn mouse_look_requires_right_button_and_is_independent_of_dt()
    {
        let controller = Camera3dController::new(5.0);
        let mut input  = Input::new();
        input.add_mouse_delta(100.0, -50.0);
        let mut a = camera();
        controller.update(&mut a, &input, 0.1);
        assert_eq!(a.target, camera().target);
        input.mouse_pressed(MouseButton::Right);
        let mut b = camera();
        controller.update(&mut a, &input, 0.01);
        controller.update(&mut b, &input, 1.0);
        assert_eq!(a.target, b.target);
        assert!(a.target.x > 0.0 && a.target.y > 0.0);
        assert!((a.target.length() - 1.0).abs() < 0.0001);
    }

    #[test]
    fn extreme_mouse_and_scroll_keep_projection_and_pitch_valid()
    {
        let mut cam   = camera();
        let mut input = Input::new();
        input.mouse_pressed(MouseButton::Right);
        input.add_mouse_delta(0.0, -100000.0);
        input.add_scroll_delta(100000.0);
        let controller = Camera3dController::new(5.0);
        controller.update(&mut cam, &input, 0.0);
        assert!(cam.target.y > 0.99 && cam.target.y < 1.0);
        assert_eq!(cam.fovy, 10.0_f32.to_radians());
        input.end_frame();
        input.add_scroll_delta(-100000.0);
        controller.update(&mut cam, &input, 0.0);
        assert_eq!(cam.fovy, 120.0_f32.to_radians());
    }
}
