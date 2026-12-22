use std::collections::VecDeque;

#[derive(Clone, Copy)]
pub struct Position(pub [f32; 2]);

#[derive(Clone, Copy)]
pub struct Scale(pub [f32; 2]);

#[derive(Clone, Copy)]
pub struct Velocity(pub [f32; 2]);

#[derive(Clone, Copy)]
pub struct Accel(pub f32);

#[derive(Clone, Copy)]
pub struct Lifetime(pub f32);

#[derive(Clone, Copy)]
pub struct CurrLifetime(pub f32);

#[derive(Clone, Copy)]
pub struct Color(pub [f32; 4]);

#[derive(Clone, Copy)]
pub struct Rotation(pub f32);

#[derive(Clone, Copy)]
pub struct AngularVelocity(pub f32);

#[derive(Clone)]
pub struct Trail(pub VecDeque<[f32; 2]>);
