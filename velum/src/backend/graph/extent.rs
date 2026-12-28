use super::*;

impl RenderGraph
{
    /// Width and height are resolved at compilation. Keep the descriptor's layer count.

    pub fn create_surface_texture(&mut self, desc: wgpu::TextureDescriptor<'static>, scale: [f32; 2],) -> ResourceId
    {
        let id = self.create_texture(desc);
        self.relative.insert(self.versions[id].handle, scale);
        id
    }

    pub(super) fn resolve(&mut self, surface: Option<[u32; 2]>) -> Result<(), GraphError>
    {
        let device = self.allocator.context().device();
        let limits = device.limits();
        for (&id, &scale) in &self.relative
        {
            let Some(GraphResource::TransientTexture(d)) = self.resources.get_mut(id) else
            {
                continue;
            };
            let [w, h] = surface.ok_or(GraphError::InvalidExtent(id))?;
            let resolve = |n: u32, factor: f32|
            {
                let x = f64::from(n) * f64::from(factor);
                if !x.is_finite()
                    || x <= 0.0
                    || x.ceil() > f64::from(u32::MAX)
                {
                    return Err(GraphError::InvalidExtent(id));
                }
                Ok(x.ceil() as u32)
            };
            if d.dimension != wgpu::TextureDimension::D2
            {
                return Err(GraphError::InvalidExtent(id));
            }
            d.size.width  = resolve(w, scale[0])?;
            d.size.height = resolve(h, scale[1])?;
        }
        for (id, r) in self.resources.entries()
        {
            if let GraphResource::TransientBuffer(d) = r
            {
                if d.size == 0
                    || d.size > crate::backend::buffer::BufferArena::PAGE_SIZE
                    || d.usage.is_empty()
                    || d
                        .usage
                        .intersects(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::MAP_WRITE)
                {
                    return Err(GraphError::InvalidResource(id));
                }
            }
            let GraphResource::TransientTexture(d) = r else
            {
                continue;
            };
            let s      = d.size;
            let (x, y) = d.format.block_dimensions();
            let max = match d.dimension
            {
                wgpu::TextureDimension::D1 => [limits.max_texture_dimension_1d, 1, 1],
                wgpu::TextureDimension::D2 => [
                    limits.max_texture_dimension_2d,
                    limits.max_texture_dimension_2d,
                    limits.max_texture_array_layers,
                ],
                wgpu::TextureDimension::D3 => [limits.max_texture_dimension_3d; 3],
            };
            if !(1..=max[0]).contains(&s.width)
                || !(1..=max[1]).contains(&s.height)
                || !(1..=max[2]).contains(&s.depth_or_array_layers)
                || s.width  % x  != 0
                || s.height % y != 0
                || !(1..=s.max_mips(d.dimension)).contains(&d.mip_level_count)
            {
                return Err(GraphError::InvalidExtent(id));
            }
            let features = device.features();
            let caps     = d.format.guaranteed_format_features(features);
            if d.usage.is_empty()
                || !features.contains(d.format.required_features())
                || !caps.allowed_usages.contains(d.usage)
                || !caps.flags.sample_count_supported(d.sample_count)
                || (d.sample_count         != 1
                && (d.mip_level_count      != 1
                || s.depth_or_array_layers != 1
                || d.dimension             != wgpu::TextureDimension::D2
                || !d.usage.contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
                || d.usage.contains(wgpu::TextureUsages::STORAGE_BINDING)))
                || d
                    .view_formats
                    .iter()
                    .any(|f| f.remove_srgb_suffix() != d.format.remove_srgb_suffix())
            {
                return Err(GraphError::InvalidResource(id));
            }
        }
        for (node_id, node) in self.nodes.entries()
        {
            let PassContext::Render { attachement, .. } = &node.pass else
            {
                continue;
            };
            let mut shape        = None;
            let mut surface_seen = false;
            if attachement.colors.len() > (limits.max_color_attachments as usize).min(pass::attachement::COLOR_SLOTS)
            {
                return Err(GraphError::InvalidTargets(node_id));
            }
            let mut check = |id: ResourceId|
            {
                let (size, samples, mips, dim) = match &self.resources[self.versions[id].handle]
                {
                    GraphResource::TransientTexture(d) =>
                    {
                        (d.size, d.sample_count, d.mip_level_count, d.dimension)
                    }
                    GraphResource::ImportedTexture(t) =>
                    {
                        let t = t.as_raw();
                        (
                            t.size(),
                            t.sample_count(),
                            t.mip_level_count(),
                            t.dimension(),
                        )
                    }
                    _ => return Err(GraphError::ExpectedTexture(id)),
                };
                let current = ([size.width, size.height], samples);
                if size.depth_or_array_layers != 1
                    || dim                    != wgpu::TextureDimension::D2
                    || mips                   != 1
                    || shape.replace(current).is_some_and(|s| s != current)
                {
                    return Err(GraphError::InvalidTargets(node_id));
                }
                Ok(())
            };
            for color in attachement.colors.iter().flatten()
            {
                match color.target
                {
                    pass::PassTarget::Offscreen(id) => check(id)?,
                    pass::PassTarget::Surface if surface_seen =>
                    {
                        return Err(GraphError::InvalidTargets(node_id));
                    }
                    pass::PassTarget::Surface => surface_seen = true,
                }
            }
            if let Some(depth) = &attachement.depth
            {
                check(depth.target)?;
            }
            if surface_seen
                && shape.is_some_and(|(size, n)| n != 1 || surface.is_some_and(|s| s != size))
            {
                return Err(GraphError::InvalidTargets(node_id));
            }
        }
        Ok(())
    }
}
