// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::*;
use crate::backend::{pass::ComputeOperation, target::RenderTarget};
use crate::effects::{EffectError, EffectInputDesc, EffectInputKind};

struct Noop;
impl ComputeOperation for Noop
{
    fn execute(&mut self, _: &mut crate::backend::pass::ComputePass<'_>, _: &mut RenderData,) -> Result<(), PassError>
    {
        Ok(())
    }
}
struct TestEffect
{
    passes: PassList,
    output: RenderTarget,
}
impl TestEffect
{
    fn new() -> Self
    {
        let mut passes = PassList::new();
        passes.insert(pass::compute(Some("Effect compute 1"), Noop,));
        passes.insert(pass::compute(Some("Effect compute 2"), Noop,));
        let (device, queue) = wgpu::Device::noop(&Default::default());
        let context         = crate::backend::context::from_raw(device, queue);
        Self
        {
            passes,
            output: crate::backend::target::create_target(&context, &crate::backend::target::RenderTargetDescriptor
                {
                    label: "test effect",
                    size: crate::backend::target::TargetSize::Fixed
                    {
                        width:  1,
                        height: 1
                    },
                    format:       wgpu::TextureFormat::Rgba8Unorm,
                    usage:        wgpu::TextureUsages::RENDER_ATTACHMENT,
                    sample_count: 1,
                })
                .unwrap(),
        }
    }
}
impl RenderEffect for TestEffect
{
    fn inputs(&self) -> &[EffectInputDesc]
    {
        &[EffectInputDesc
        {
            name:     "source",
            required: true,
            kind:     EffectInputKind::Color,
        }]
    }
    fn set_input(&mut self, _: &str, _: RenderTarget) -> Result<(), EffectError>
    {
        Ok(())
    }
    fn prepare(&mut self) -> Result<(), EffectError>
    {
        Ok(())
    }
    fn output(&self) -> RenderTarget
    {
        self.output.clone()
    }
    fn bypass_input(&self) -> Option<&str>
    {
        Some("source")
    }
    fn passes(&self) -> &PassList
    {
        &self.passes
    }
    fn passes_mut(&mut self) -> &mut PassList
    {
        &mut self.passes
    }
}
#[test]
fn blocks_move_as_a_unit_and_cannot_be_duplicated()
{
    let mut renderer = SceneRenderer::new();
    let local        = renderer.add_pass(pass::compute(Some("Local compute"), Noop,));
    let effect       = renderer.add_effect(TestEffect::new());
    let anchor       = renderer.append_effect(effect).unwrap();
    assert!(renderer.append_effect(effect).is_err());
    renderer
        .insert_before(ScheduleAnchor::Local(local), anchor)
        .unwrap();
    assert!(matches!(
        renderer.schedule()[0],
        ScheduledPass::Effect { .. }
    ));
    assert!(matches!(
        renderer.schedule()[1],
        ScheduledPass::Effect { .. }
    ));
    assert!(matches!(renderer.schedule()[2], ScheduledPass::Local(_)));
    renderer.validate().unwrap();
    renderer.remove_effect(effect).unwrap();
    assert_eq!(renderer.schedule().len(), 1);
    assert!(renderer.effect::<TestEffect>(effect).is_err());
}
#[test]
fn graph_rejects_cycles_and_reversed_producers_transactionally()
{
    let mut renderer = SceneRenderer::new();
    let a            = renderer.add_effect(TestEffect::new());
    let b            = renderer.add_effect(TestEffect::new());
    renderer
        .connect(b, "source", EffectSource::Output(a))
        .unwrap();
    assert!(
        renderer
            .connect(a, "source", EffectSource::Output(b))
            .is_err()
    );
    renderer.append_effect(a).unwrap();
    renderer.append_effect(b).unwrap();
    assert!(
        renderer
            .insert_before(ScheduleAnchor::Effect(a), ScheduleAnchor::Effect(b))
            .is_err()
    );
    renderer.validate().unwrap();
    assert!(
        renderer
            .connect(a, "typo", EffectSource::Output(b))
            .is_err()
    );
    renderer.remove_effect(a).unwrap();
    assert!(renderer.validate().is_err());
}
#[test]
fn changing_internal_passes_is_detected()
{
    let mut renderer = SceneRenderer::new();
    let id           = renderer.add_effect(TestEffect::new());
    renderer.append_effect(id).unwrap();
    renderer
        .effect_mut::<TestEffect>(id)
        .unwrap()
        .passes
        .insert(pass::compute(Some("Additional compute"), Noop,));
    assert!(renderer.validate().is_err());
}
use crate::backend::pass::PassList;
