// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use new_collection::Arena;
use std::sync::{Mutex, MutexGuard, OnceLock};

use crate::backend::context;

use super::resource::TextResource;

pub(super) struct TextContext
{
    pub(super) font_system: glyphon::FontSystem,
    pub(super) swash_cache: glyphon::SwashCache,
    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) cache:   glyphon::Cache,
    pub(super) atlas:   glyphon::TextAtlas,
    pub(super) texts:   Arena<TextResource>,
    pub(super) pending: Vec<std::sync::Arc<super::draw::TextBatch>>,
}

static CONTEXT: OnceLock<Mutex<TextContext>> = OnceLock::new();

pub(super) fn try_context() -> Result<MutexGuard<'static, TextContext>, super::TextError>
{
    CONTEXT
        .get()
        .ok_or(super::TextError::NotInitialized)?
        .lock()
        .map_err(|_| super::TextError::Poisoned)
}

pub(super) fn reset_frame()
{
    if let Some(context) = CONTEXT.get()
    {
        let mut context = context.lock().expect("Text context mutex is poisoned");
        let pending     = std::mem::take(&mut context.pending);
        if !pending.is_empty()
        {
            context.atlas.trim();
            for batch in pending
            {
                batch
                    .inner
                    .lock()
                    .expect("Text batch mutex is poisoned")
                    .state = super::draw::FrameState::Idle;
            }
        }
    }
}

impl TextContext
{
    fn init(format: wgpu::TextureFormat) -> Self
    {
        let ctx   = context::context(None);
        let fs    = glyphon::FontSystem::new();
        let sc    = glyphon::SwashCache::new();
        let cache = glyphon::Cache::new(&ctx.device);
        let atlas = glyphon::TextAtlas::new(&ctx.device, &ctx.queue, &cache, format);
        let texts = Arena::new();

        TextContext
        {
            font_system: fs,
            swash_cache: sc,
            cache,
            atlas,
            texts,
            pending: Vec::new(),
        }
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) fn font_system(&self) -> &glyphon::FontSystem
    {
        &self.font_system
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) fn font_system_mut(&mut self) -> &mut glyphon::FontSystem
    {
        &mut self.font_system
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) fn swash_cache(&self) -> &glyphon::SwashCache
    {
        &self.swash_cache
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) fn swash_cache_mut(&mut self) -> &mut glyphon::SwashCache
    {
        &mut self.swash_cache
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) fn cache(&self) -> &glyphon::Cache
    {
        &self.cache
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) fn cache_mut(&mut self) -> &mut glyphon::Cache
    {
        &mut self.cache
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) fn atlas(&self) -> &glyphon::TextAtlas
    {
        &self.atlas
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) fn atlas_mut(&mut self) -> &mut glyphon::TextAtlas
    {
        &mut self.atlas
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) fn texts(&self) -> &Arena<TextResource>
    {
        &self.texts
    }

    #[allow(
        dead_code,
        reason = "API du moteur conservee pour les autres scenes et modules."
    )]
    pub(super) fn texts_mut(&mut self) -> &mut Arena<TextResource>
    {
        &mut self.texts
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitError
{
    AlreadyInitialized,
}

impl std::fmt::Display for InitError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::AlreadyInitialized => f.write_str("Text context already initialized"),
        }
    }
}

impl std::error::Error for InitError
{
}

pub fn init(format: wgpu::TextureFormat) -> Result<(), InitError>
{
    if CONTEXT.get().is_some()
    {
        return Err(InitError::AlreadyInitialized);
    }

    CONTEXT
        .set(Mutex::new(TextContext::init(format)))
        .map_err(|_| InitError::AlreadyInitialized)
}

/// Locks the text context. Do not call while already holding its guard.
#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub(super) fn context() -> MutexGuard<'static, TextContext>
{
    CONTEXT
        .get()
        .expect("Text context is not initialized")
        .lock()
        .expect("Text context mutex is poisoned")
}
