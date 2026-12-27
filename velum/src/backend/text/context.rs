//! Explicit, independently owned Glyphon resources.
use crate::backend::context::Context;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct TextSystem
{
    pub(super) gpu:   Context,
    pub(super) inner: Arc<Mutex<TextContext>>,
}
pub(super) struct TextContext
{
    pub font_system: glyphon::FontSystem,
    pub swash_cache: glyphon::SwashCache,
    pub cache:       glyphon::Cache,
    pub atlas:       glyphon::TextAtlas,
}
impl TextSystem
{
    pub fn new(gpu: &Context, format: wgpu::TextureFormat) -> Self
    {
        let cache = glyphon::Cache::new(gpu.device());
        let atlas = glyphon::TextAtlas::new(gpu.device(), gpu.queue(), &cache, format);
        Self
        {
            gpu: gpu.clone(),
            inner: Arc::new(Mutex::new(TextContext
                    {
                        font_system: glyphon::FontSystem::new(),
                        swash_cache: glyphon::SwashCache::new(),
                        cache,
                        atlas,
                    })),
        }
    }
    pub fn context(&self) -> &Context
    {
        &self.gpu
    }
}
