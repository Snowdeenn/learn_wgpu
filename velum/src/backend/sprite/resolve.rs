use crate::backend::{RenderError, RenderResult, texture::TextureResource};
use super::Sprite;

#[derive(Debug, Clone, Copy)]
pub struct ResolvedSprite
{
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub layer:  u32,
}

pub fn resolve_sprite(sprite: &Sprite) -> RenderResult<ResolvedSprite>
{
    let mut resolved = ResolvedSprite
    {
        uv_min: [0.0; 2],
        uv_max: [1.0; 2],
        layer:  0
    };

    let (texture, ..) = match sprite
    {
        Sprite::Separate { texture, indices }
        | Sprite::Array {
            texture, indices, ..
        }
        | Sprite::Atlas {
            texture, indices, ..
        }
        | Sprite::Animated {
            texture, indices, ..
        } => (texture, indices),
    };

    match (sprite, texture.resource())
    {
        (Sprite::Separate { .. }, TextureResource::Separate(_)) => resolved.layer = 0,
        (Sprite::Array { layer, .. }, TextureResource::Array(resource))
        | (
            Sprite::Animated {
                current_layer: layer,
                ..
            },
            TextureResource::Array(resource),
        ) =>
        {
            if *layer >= resource.texture.as_raw().depth_or_array_layers()
            {
                return Err(RenderError::new("sprites", "texture layer out of bounds"));
            }
            resolved.layer = *layer;
        }
        (Sprite::Atlas { region, .. }, TextureResource::Atlas { atlas, .. }) =>
        {
            if !region.texture().same_texture(atlas.texture())
            {
                return Err(RenderError::new("sprites", "atlas region belongs to another texture"));
            }
            let region = region.region();
            resolved.uv_min = region.uv_min;
            resolved.uv_max = region.uv_max;
            resolved.layer  = 0;
        }
        _ => return Err(RenderError::new("sprites", "texture kind mismatch")),
    }
    Ok(resolved)
}