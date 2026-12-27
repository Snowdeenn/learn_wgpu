// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{TextError, TextInstance, TextPlacement, TextResource, TextSpace, TextSystem, context};
use crate::camera::Camera2D;
use crate::backend::FrameRetention;

use std::sync::Arc;
use std::sync::Mutex;

/// Autonomous batch retaining its Glyphon system.
#[derive(Clone)]
pub struct TextBatch
{
    system:           TextSystem,
    pub(super) inner: Arc<Mutex<BatchState>>,
}
impl std::fmt::Debug for TextBatch
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        f.write_str("TextBatch")
    }
}
pub(super) struct BatchState
{
    renderer:         glyphon::TextRenderer,
    viewport:         glyphon::Viewport,
    pub(super) state: FrameState,
}
pub fn create_batch(system: &TextSystem) -> Result<TextBatch, TextError>
{
    let mut context = system.inner.lock().map_err(|_| TextError::Poisoned)?;
    let viewport    = glyphon::Viewport::new(system.gpu.device(), &context.cache);
    let renderer = glyphon::TextRenderer::new(
        &mut context.atlas,
        system.gpu.device(),
        wgpu::MultisampleState::default(),
        None,
    );
    Ok(TextBatch
        {
            system: system.clone(),
            inner: Arc::new(Mutex::new(BatchState
                    {
                        renderer,
                        viewport,
                        state: FrameState::Idle,
                    })),
        })
}
// Retain prepared data on the existing frame lifecycle, without a GPU registry.
struct Pending(TextBatch);
impl Drop for Pending
{
    fn drop(&mut self)
    {
        if let Ok(mut context) = self.0.system.inner.lock()
        {
            if let Ok(mut batch) = self.0.inner.lock()
            {
                context.atlas.trim();
                batch.state = FrameState::Idle;
            }
        }
    }
}

/// Physical target size, window DPI and the same camera used for the scene.
pub struct TextView<'a>
{
    pub resolution:   [u32; 2],
    pub scale_factor: f32,
    pub camera:       &'a Camera2D,
}

impl TextView<'_>
{
    pub(super) fn validate(&self) -> Result<(), TextError>
    {
        if self
            .resolution
            .iter()
            .any(|&size| size == 0 || size > i32::MAX as u32)
            || !self.scale_factor.is_finite()
            || self.scale_factor <= 0.0
            || !self.camera.pos().x.is_finite()
            || !self.camera.pos().y.is_finite()
        {
            return Err(TextError::InvalidView);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameState
{
    Idle,
    Failed,
    Prepared,
    Drawn,
}

impl FrameState
{
    pub(super) fn begin(&mut self) -> Result<(), TextError>
    {
        if *self != Self::Idle
        {
            return Err(TextError::FramePending);
        }
        // Any validation or Glyphon failure leaves this frame undrawable.
        *self = Self::Failed;
        Ok(())
    }

    pub(super) fn can_draw(&self) -> Result<(), TextError>
    {
        match self
        {
            Self::Prepared => Ok(()),
            Self::Drawn    => Err(TextError::AlreadyDrawn),
            _              => Err(TextError::NotPrepared),
        }
    }
}

pub(super) struct ResolvedPlacement
{
    pub position: [f32; 2],
    pub scale:    f32,
    pub bounds:   glyphon::TextBounds,
    pub color:    glyphon::Color,
}

pub(super) fn resolve(
    placement: TextPlacement,
    size: [f32; 2],
    view: &TextView<'_>,
) -> Result<ResolvedPlacement, TextError>
{
    if !placement
        .position
        .iter()
        .chain(placement.color.iter())
        .all(|v| v.is_finite())
        || !placement
            .anchor
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        || !placement.scale.is_finite()
        || placement.scale <= 0.0
    {
        return Err(TextError::InvalidPlacement);
    }
    let (position, scale) = match placement.space
    {
        TextSpace::Screen => (
            placement.position.map(|v| v * view.scale_factor),
            placement.scale * view.scale_factor,
        ),
        TextSpace::World => (
            view
                .camera
                .world_to_screen(placement.position, view.resolution),
            placement.scale * view.camera.zoom(),
        ),
    };
    let position = [
        position[0] - size[0] * placement.anchor[0] * scale,
        position[1] - size[1] * placement.anchor[1] * scale,
    ];
    if !scale.is_finite()
        || !position.iter().all(|v| v.is_finite())
    {
        return Err(TextError::InvalidPlacement);
    }
    let mut bounds = glyphon::TextBounds
    {
        left:   0,
        top:    0,
        right:  view.resolution[0] as i32,
        bottom: view.resolution[1] as i32,
    };
    if let Some(clip) = placement.clip
    {
        if !clip
            .min
            .iter()
            .chain(clip.max.iter())
            .all(|v| v.is_finite())
            || clip.min[0] > clip.max[0]
            || clip.min[1] > clip.max[1]
        {
            return Err(TextError::InvalidPlacement);
        }
        bounds.left = ((clip.min[0] * view.scale_factor).floor() as i32).clamp(0, bounds.right);
        bounds.top  = ((clip.min[1] * view.scale_factor).floor() as i32).clamp(0, bounds.bottom);
        bounds.right =
            ((clip.max[0] * view.scale_factor).ceil() as i32).clamp(bounds.left, bounds.right);
        bounds.bottom =
            ((clip.max[1] * view.scale_factor).ceil() as i32).clamp(bounds.top, bounds.bottom);
    }
    let [r, g, b, a] = placement
        .color
        .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    Ok(ResolvedPlacement
        {
            position,
            scale,
            bounds,
            color: glyphon::Color::rgba(r, g, b, a),
        })
}

pub(super) fn ordered_instances<T: TextInstance>(instances: &[T],) -> Vec<(TextResource, TextPlacement)>
{
    let mut ordered: Vec<_> = instances
        .iter()
        .map(|text| (text.text(), text.placement()))
        .collect();
    // Stable sort: preserve overlap order within each space, including repeated resources.
    ordered.sort_by_key(|(_, placement)| placement.space == TextSpace::Screen);
    ordered
}

/// Prepare this batch once per frame, including for an empty list.
/// A failed attempt must be followed by submission or discard before retrying.
pub fn prepare<T: TextInstance>(
    retention: &mut FrameRetention,
    batch: &TextBatch,
    instances: &[T],
    view: &TextView<'_>,
) -> Result<(), TextError>
{
    let _scope      = crate::profile_scope!("text.prepare");
    let mut context = batch.system.inner.lock().map_err(|_| TextError::Poisoned)?;
    let mut inner   = batch.inner.lock().map_err(|_| TextError::Poisoned)?;
    inner.state.begin()?;
    retention.retain(Pending(batch.clone()));
    view.validate()?;
    let context::TextContext {
        font_system,
        swash_cache,
        atlas,
        ..
    } = &mut *context;
    let instances = ordered_instances(instances);
    for (text, _) in &instances
    {
        if !Arc::ptr_eq(&text.system.inner, &batch.system.inner)
        {
            return Err(TextError::ForeignSystem);
        }
    }
    // Lock each distinct buffer once: repeated instances of one text are valid.
    let mut unique = Vec::<TextResource>::new();
    for (text, _) in &instances
    {
        if !unique
            .iter()
            .any(|other| Arc::ptr_eq(&other.inner, &text.inner))
        {
            unique.push(text.clone());
        }
    }
    let mut buffers = unique
        .iter()
        .map(|text| text.inner.lock().map_err(|_| TextError::Poisoned))
        .collect::<Result<Vec<_>, _>>()?;
    for text in &mut buffers
    {
        text.buffer.shape_until_scroll(font_system, false);
    }
    let mut areas = Vec::with_capacity(instances.len());
    for (text, placement) in instances
    {
        let index = unique
            .iter()
            .position(|other| Arc::ptr_eq(&other.inner, &text.inner))
            .unwrap();
        let text      = &buffers[index];
        let placement = resolve(placement, text.size(), view)?;
        areas.push(glyphon::TextArea
            {
                buffer:        &text.buffer,
                left:          placement.position[0],
                top:           placement.position[1],
                scale:         placement.scale,
                bounds:        placement.bounds,
                default_color: placement.color,
                custom_glyphs: &[],
            });
    }
    let BatchState {
        renderer,
        viewport,
        state,
    } = &mut *inner;
    viewport.update(
        batch.system.gpu.queue(),
        glyphon::Resolution
        {
            width:  view.resolution[0],
            height: view.resolution[1],
        },
    );
    renderer
        .prepare(
        batch.system.gpu.device(),
        batch.system.gpu.queue(),
        font_system,
        atlas,
        viewport,
        areas,
        swash_cache,
    )
        .map_err(TextError::Prepare)?;
    *state = FrameState::Prepared;
    Ok(())
}

pub fn draw(batch: &TextBatch, pass: &mut crate::backend::pass::RenderPass<'_>) -> Result<(), TextError>
{
    let _scope    = crate::profile_scope!("text.draw");
    let context   = batch.system.inner.lock().map_err(|_| TextError::Poisoned)?;
    let mut inner = batch.inner.lock().map_err(|_| TextError::Poisoned)?;
    inner.state.can_draw()?;
    inner.state = FrameState::Failed;
    inner
        .renderer
        .render(&context.atlas, &inner.viewport, pass)
        .map_err(TextError::Render)?;
    inner.state = FrameState::Drawn;
    crate::backend::report::text_draw();
    Ok(())
}

/// Call only after submitting the command buffer containing the text draw.
pub fn submitted()
{
    //crate::backend::discard();
}

/// Call only after dropping all encoders/command buffers for the abandoned frame.
/// Those commands must never be submitted after another text batch is prepared.
pub fn discard()
{
    //crate::backend::discard();
}
