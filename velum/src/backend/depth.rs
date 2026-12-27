// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Cible de profondeur et conventions de profondeur des dessins 2D.
//!
//! Associer le format et l’état de profondeur au pipeline et à l’attachment
//! de la passe. La profondeur calculée depuis Y suit la convention de ce module.

use super::target::{self, RenderTargetDescriptor, RenderTarget, TargetSize};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub fn depth_from_ground_y(y: f32, min_y: f32, max_y: f32) -> f32
{
    assert!(y.is_finite() && min_y.is_finite() && max_y.is_finite() && max_y > min_y);
    let t = ((y - min_y) / (max_y - min_y)).clamp(0.0, 1.0);
    0.99 - t * 0.98
}
/// Shares the scene color target's window resize policy.
pub struct DepthTarget
{
    target: RenderTarget,
}
impl DepthTarget
{
    pub fn new(context: &super::context::Context, [width, height]: [u32; 2]) -> Self
    {
        Self
        {
            target: target::create_target(context, &RenderTargetDescriptor
                {
                    label: "Scene depth",
                    size: TargetSize::Window
                    {
                        width,
                        height
                    },
                    format:       FORMAT,
                    usage:        wgpu::TextureUsages::RENDER_ATTACHMENT,
                    sample_count: 1,
                })
                .expect("Invalid render target"),
        }
    }
    pub fn target(&self) -> RenderTarget
    {
        self.target.clone()
    }
}
pub fn opaque_state() -> wgpu::DepthStencilState
{
    wgpu::DepthStencilState
    {
        format:              FORMAT,
        depth_write_enabled: Some(true),
        depth_compare:       Some(wgpu::CompareFunction::LessEqual),
        stencil:             Default::default(),
        bias:                Default::default(),
    }
}
