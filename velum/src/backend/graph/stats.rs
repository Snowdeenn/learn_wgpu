use super::*;

fn bytes(resource: &GraphResource) -> Option<u64>
{
    let d = match resource
    {
        GraphResource::TransientBuffer(d) => return Some(d.size),
        GraphResource::TransientTexture(d) => d,
        _ => return None,
    };
    let (x, y)    = d.format.block_dimensions();
    let block     = u64::from(d.format.block_copy_size(None)?);
    let mut total = 0u64;
    for mip in 0..d.mip_level_count
    {
        let size  = d.size.mip_level_size(mip, d.dimension);
        let mut n = block;
        for factor in [
            size.width.div_ceil(x),
            size.height.div_ceil(y),
            size.depth_or_array_layers,
            d.sample_count,
        ]
        {
            n = n.checked_mul(factor.into())?;
        }
        total = total.checked_add(n)?;
    }
    Some(total)
}

pub(super) fn measure(
    g: &RenderGraph,
    plan: &PhysicalAllocationPlan,
    life: &ResourceLifeTimes,
    s: &mut GraphCompilationStats,
)
{
    s.kept_passes      = g.nodes.len() as u64;
    s.kept_versions    = g.versions.len() as u64;
    s.culled_passes    = s.declared_passes - s.kept_passes;
    s.culled_resources = s.declared_resources - g.resources.len() as u64;
    s.transients       = plan.mapping.len() as u64;
    s.imports          = g.resources.len() as u64 - s.transients;
    s.allocations      = plan.allocations.len() as u64;
    s.reuses           = s.transients - s.allocations;
    s.reuse_ratio      = s.reuses as f64 / s.transients.max(1) as f64;
    for (_, node) in g.nodes.entries()
    {
        if matches!(
            node.pass,
            PassContext::Render {
                operation: GraphOperation::Deferred(_),
                ..
            } | PassContext::Compute {
                operation: GraphOperation::Deferred(_),
                ..
            }
        )
        {
            s.factories += 1;
        }
    }
    let mut events = Vec::new();
    s.logical_bytes  = Some(0);
    s.physical_bytes = Some(0);
    for ids in &plan.allocations
    {
        let resource = &g.resources[ids[0]];
        let texture  = resource.is_texture();
        if texture
        {
            s.textures += 1;
        }
        else
        {
            s.buffers += 1;
        }
        let size = bytes(resource);
        s.physical_bytes = s.physical_bytes.and_then(|n| n.checked_add(size?));
        for id in ids
        {
            s.logical_bytes = s.logical_bytes.and_then(|n| n.checked_add(size?));
            let t = life.resources[id];
            events.push((t.first, true, texture, size));
            events.push((t.last + 1, false, texture, size));
        }
    }
    s.saved_bytes = s
        .logical_bytes
        .and_then(|n| n.checked_sub(s.physical_bytes?));
    events.sort_unstable();
    let (mut textures, mut buffers, mut active) = (0u64, 0u64, Some(0u64));
    s.peak_bytes = Some(0);
    for (_, start, texture, size) in events
    {
        let count = if texture
        {
            &mut textures
        }
        else
        {
            &mut buffers
        };
        if start
        {
            *count += 1;
        }
        else
        {
            *count -= 1;
        }
        active = active.and_then(|n|
            {
                if start
                {
                    n.checked_add(size?)
                }
                else
                {
                    n.checked_sub(size?)
                }
            });
        s.peak_bytes     = s.peak_bytes.and_then(|n| Some(n.max(active?)));
        s.peak_resources = s.peak_resources.max(textures + buffers);
        s.peak_textures  = s.peak_textures.max(textures);
        s.peak_buffers   = s.peak_buffers.max(buffers);
    }
}

#[test]
fn blocks_layers_samples_and_volume_mips()
{
    let mut d = wgpu::TextureDescriptor
    {
        label:     None,
        dimension: wgpu::TextureDimension::D2,
        size: wgpu::Extent3d
        {
            width:                 8,
            height:                8,
            depth_or_array_layers: 2,
        },
        format:          wgpu::TextureFormat::Bc1RgbaUnorm,
        mip_level_count: 3,
        sample_count:    1,
        usage:           wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats:    &[],
    };
    assert_eq!(bytes(&GraphResource::TransientTexture(d.clone())), Some(96));
    d.format    = wgpu::TextureFormat::Rgba8Unorm;
    d.dimension = wgpu::TextureDimension::D3;
    assert_eq!(
        bytes(&GraphResource::TransientTexture(d.clone())),
        Some((128 + 16 + 4) * 4)
    );
    d.dimension                  = wgpu::TextureDimension::D2;
    d.size.depth_or_array_layers = 1;
    d.sample_count               = 4;
    d.mip_level_count            = 1;
    assert_eq!(bytes(&GraphResource::TransientTexture(d)), Some(1024));
}
