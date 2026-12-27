// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::hash::Hash;

use std::collections::HashSet;

use winit::{event::MouseButton, keyboard::KeyCode};

#[derive(Debug, Clone)]
struct ButtonState<T>
{
    held:         HashSet<T>,
    just_pressed: HashSet<T>,
}

impl<T> Default for ButtonState<T>
{
    fn default() -> Self
    {
        Self
        {
            held:         HashSet::new(),
            just_pressed: HashSet::new(),
        }
    }
}

impl<T> ButtonState<T>
where
    T: Copy + Eq + Hash,
{
    fn press(&mut self, button: T) -> bool
    {
        if !self.held.insert(button)
        {
            return false;
        }

        self.just_pressed.insert(button);
        true
    }

    fn release(&mut self, button: T)
    {
        self.held.remove(&button);
    }

    fn is_pressed(&self, button: T) -> bool
    {
        self.held.contains(&button)
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    fn is_just_pressed(&self, button: T) -> bool
    {
        self.just_pressed.contains(&button)
    }

    fn end_frame(&mut self)
    {
        self.just_pressed.clear();
    }
}

#[derive(Debug, Clone, Default)]
pub struct Input
{
    keyboard:       ButtonState<KeyCode>,
    mouse:          ButtonState<MouseButton>,
    mouse_position: (f32, f32),
    mouse_delta:    (f32, f32),
    scroll_delta:   f32,
}

impl Input
{
    pub fn new() -> Input
    {
        Default::default()
    }

    pub fn pressed(&mut self, key_code: KeyCode)
    {
        self.keyboard.press(key_code);
    }

    pub fn released(&mut self, key_code: KeyCode)
    {
        self.keyboard.release(key_code);
    }

    pub fn is_pressed(&self, key_code: KeyCode) -> bool
    {
        self.keyboard.is_pressed(key_code)
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub fn is_just_pressed(&self, key_code: KeyCode) -> bool
    {
        self.keyboard.is_just_pressed(key_code)
    }

    pub fn mouse_pressed(&mut self, button: MouseButton)
    {
        if self.mouse.press(button)
            && button == MouseButton::Left
        {
        }
    }

    pub fn mouse_release(&mut self, button: MouseButton)
    {
        self.mouse.release(button);
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub fn is_mouse_pressed(&self, button: MouseButton) -> bool
    {
        self.mouse.is_pressed(button)
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub fn is_mouse_just_pressed(&self, button: MouseButton) -> bool
    {
        self.mouse.is_just_pressed(button)
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub fn is_mouse_released(&self, button: MouseButton) -> bool
    {
        !self.mouse.is_pressed(button)
    }

    pub fn set_mouse_position(&mut self, x: f32, y: f32)
    {
        self.mouse_position = (x, y);
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub fn mouse_position(&self) -> (f32, f32)
    {
        self.mouse_position
    }

    /// Accumule les mouvements relatifs reçus pendant la frame.

    pub fn add_mouse_delta(&mut self, dx: f32, dy: f32)
    {
        self.mouse_delta.0 += dx;
        self.mouse_delta.1 += dy;
    }

    pub fn mouse_delta(&self) -> (f32, f32)
    {
        self.mouse_delta
    }

    /// Défilement vertical en lignes ; une valeur positive zoome vers l'avant.

    pub fn add_scroll_delta(&mut self, lines: f32)
    {
        self.scroll_delta += lines;
    }

    pub fn scroll_delta(&self) -> f32
    {
        self.scroll_delta
    }

    pub fn end_frame(&mut self)
    {
        self.keyboard.end_frame();
        self.mouse.end_frame();
        self.mouse_delta  = (0.0, 0.0);
        self.scroll_delta = 0.0;
    }
}

#[cfg(test)]
mod camera_input_tests
{
    use super::*;

    #[test]
    fn frame_deltas_accumulate_then_reset_without_releasing_held_keys()
    {
        let mut input = Input::new();
        input.pressed(KeyCode::KeyW);
        input.add_mouse_delta(2.0, -3.0);
        input.add_mouse_delta(4.0, 1.0);
        input.add_scroll_delta(1.0);
        input.add_scroll_delta(0.5);
        assert_eq!(input.mouse_delta(), (6.0, -2.0));
        assert_eq!(input.scroll_delta(), 1.5);
        input.end_frame();
        assert_eq!(input.mouse_delta(), (0.0, 0.0));
        assert_eq!(input.scroll_delta(), 0.0);
        assert!(input.is_pressed(KeyCode::KeyW));
    }
}
