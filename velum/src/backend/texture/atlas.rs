// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::context::Context;
use super::*;
use std::{path::Path, sync::Arc};
use std::collections::HashMap;

#[derive(Debug, serde::Deserialize)]
pub struct AtlasRect {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct AtlasRegion
{
    pub origin: [u32; 2],
    pub size:   [u32; 2],
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
}

#[derive(Debug, Clone)]
pub struct TextureAtlas
{
    inner: Arc<TextureAtlasInner>,
}

#[derive(Debug)]
struct TextureAtlasInner
{
    texture: Texture,
    regions: Vec<AtlasRegion>,
    names:   HashMap<String, usize>,
}

/// Conserve directement l'atlas auquel appartient la région.
#[derive(Debug, Clone)]
pub struct AtlasRegionHandle
{
    atlas: TextureAtlas,
    index: usize,
}

impl TextureAtlas
{
    pub fn texture(&self) -> &Texture
    {
        &self.inner.texture
    }

    pub fn context(&self) -> &Context
    {
        &self.inner.texture.inner.context
    }

    pub fn len(&self) -> usize
    {
        self.inner.regions.len()
    }

    pub fn is_empty(&self) -> bool
    {
        self.inner.regions.is_empty()
    }
}

impl AtlasRegionHandle
{
    pub fn region(&self) -> &AtlasRegion
    {
        &self.atlas.inner.regions[self.index]
    }

    pub fn atlas(&self) -> &TextureAtlas
    {
        &self.atlas
    }

    pub fn texture(&self) -> &Texture
    {
        self.atlas.texture()
    }
}

#[derive(Debug)]
pub enum AtlasError
{
    Texture(TextureError),
    Io(std::io::Error),
    Json(serde_json::Error),
    InvalidTexture,
    InvalidRectangle
    {
        name: String,
    },
    DuplicateName
    {
        name: String,
    },
}

impl std::fmt::Display for AtlasError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::Texture(error) => error.fmt(f),
            Self::Io(error)      => error.fmt(f),
            Self::Json(error)    => error.fmt(f),
            Self::InvalidTexture => f.write_str(
                "An atlas requires a nonempty, single-layer, \
                 single-sample D2 texture with TEXTURE_BINDING usage",
            ),
            Self::InvalidRectangle { name } =>
            {
                write!(f, "Invalid atlas rectangle: {name}")
            }
            Self::DuplicateName { name } =>
            {
                write!(f, "Duplicate atlas region name: {name}")
            }
        }
    }
}

impl std::error::Error for AtlasError
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)>
    {
        match self
        {
            Self::Texture(error) => Some(error),
            Self::Io(error)      => Some(error),
            Self::Json(error)    => Some(error),
            _                    => None,
        }
    }
}

pub fn atlas(texture: Texture, rectangles: impl IntoIterator<Item = AtlasRect>,) -> Result<TextureAtlas, AtlasError>
{
    let raw  = &texture.inner.raw;
    let size = raw.size();

    if raw.dimension()                != wgpu::TextureDimension::D2
        || size.width  == 0
        || size.height == 0
        || size.depth_or_array_layers != 1
        || raw.sample_count()         != 1
        || !raw.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)
    {
        return Err(AtlasError::InvalidTexture);
    }

    let mut regions = Vec::new();
    let mut names   = HashMap::new();

    for rect in rectangles
    {
        if names.contains_key(&rect.name)
        {
            return Err(AtlasError::DuplicateName
                {
                    name: rect.name,
                });
        }

        let right  = rect.x.checked_add(rect.width);
        let bottom = rect.y.checked_add(rect.height);

        let (right, bottom) = match (right, bottom)
        {
            (Some(right), Some(bottom))
                if rect.width
                   > 0
                   && rect.height
                   > 0
                   && right
                   <= size.width
                   && bottom
                   <= size.height =>
            {
                (right, bottom)
            }
            _ =>
            {
                return Err(AtlasError::InvalidRectangle
                    {
                        name: rect.name,
                    });
            }
        };

        let index = regions.len();

        regions.push(AtlasRegion
            {
                origin: [rect.x, rect.y],
                size:   [rect.width, rect.height],
                uv_min: [
                rect.x as f32 / size.width as f32,
                rect.y as f32 / size.height as f32,
            ],
                uv_max: [
                right as f32 / size.width as f32,
                bottom as f32 / size.height as f32,
            ],
            });

        names.insert(rect.name, index);
    }

    Ok(TextureAtlas
        {
            inner: Arc::new(TextureAtlasInner
                {
                    texture,
                    regions,
                    names,
                }),
        })
}

pub fn atlas_region(atlas: &TextureAtlas, name: &str,) -> Option<AtlasRegionHandle>
{
    let index = *atlas.inner.names.get(name)?;

    Some(AtlasRegionHandle
        {
            atlas: atlas.clone(),
            index,
        })
}

pub fn atlas_view(atlas: &TextureAtlas) -> TextureView
{
    view(
        atlas.texture(),
        &wgpu::TextureViewDescriptor
        {
            dimension: Some(wgpu::TextureViewDimension::D2),
            ..Default::default()
        },
    )
}

pub fn load_atlas(
    context: &Context,
    image_path: impl AsRef<Path>,
    regions_path: impl AsRef<Path>,
) -> Result<TextureAtlas, AtlasError>
{
    load_atlas_with(
        context,
        image_path,
        regions_path,
        LoadOptions::default(),
    )
}

pub fn load_atlas_with(
    context: &Context,
    image_path: impl AsRef<Path>,
    regions_path: impl AsRef<Path>,
    options: LoadOptions,
) -> Result<TextureAtlas, AtlasError>
{
    // Valide la syntaxe du JSON avant de charger la texture GPU.
    let json = std::fs::read_to_string(regions_path)
        .map_err(AtlasError::Io)?;

    let rectangles: Vec<AtlasRect> = serde_json::from_str(&json)
        .map_err(AtlasError::Json)?;

    let texture = load_with(context, image_path, options)
        .map_err(AtlasError::Texture)?;

    atlas(texture, rectangles)
}

impl TextureAtlas
{
    pub fn region_at(&self, index: usize) -> Option<AtlasRegionHandle>
    {
        self.inner.regions.get(index)?;
        Some(AtlasRegionHandle
            {
                atlas: self.clone(),
                index
            })
    }
}
