use super::*;
type Id = Handle<GraphResource>;

#[derive(Debug, Default)]
pub struct PhysicalAllocationPlan
{
    pub allocations: Vec<Vec<Id>>,
    pub mapping:     HashMap<Id, usize>,
}

fn compatible(a: &GraphResource, b: &GraphResource) -> bool
{
    match (a, b)
    {
        (GraphResource::TransientBuffer(a), GraphResource::TransientBuffer(b)) =>
        {
            a.size
            == b.size
            && a.usage
            == b.usage
            && !a
                .usage
                .intersects(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::MAP_WRITE)
        }
        (GraphResource::TransientTexture(a), GraphResource::TransientTexture(b)) =>
        {
            a.size
            == b.size
            && a.dimension
            == b.dimension
            && a.format
            == b.format
            && a.sample_count
            == b.sample_count
            && a.mip_level_count
            == b.mip_level_count
            && a.usage
            == b.usage
            && a.view_formats.iter().all(|f| b.view_formats.contains(f))
            && b.view_formats.iter().all(|f| a.view_formats.contains(f))
        }
        _ => false,
    }
}

pub(super) fn plan(
    resources: &DenseArena<GraphResource>,
    times: &ResourceLifeTimes,
    reusable: &std::collections::HashSet<Id>,
) -> PhysicalAllocationPlan
{
    let mut ids: Vec<_> = resources
        .entries()
        .filter_map(|(id, r)| r.is_transient().then_some(id))
        .collect();
    ids.sort_by_key(|id| (times.resources[id].first, *id));
    let mut result    = PhysicalAllocationPlan::default();
    let mut available = Vec::<(usize, Id, usize)>::new();
    for id in ids
    {
        let life     = times.resources[&id];
        let mut slot = result.allocations.len();
        if reusable.contains(&id)
        {
            if let Some((index, _, last)) = available
                .iter_mut()
                .find(|(_, other, last)|
                {
                    *last < life.first && compatible(&resources[*other], &resources[id])
                })
            {
                slot  = *index;
                *last = life.last;
            }
            else
            {
                available.push((slot, id, life.last));
            }
        }
        if slot == result.allocations.len()
        {
            result.allocations.push(Vec::new());
        }
        result.allocations[slot].push(id);
        result.mapping.insert(id, slot);
    }
    result
}

#[test]
fn device_free_linear_scan()
{
    let mut resources = DenseArena::new();
    let mut times     = ResourceLifeTimes::default();
    let mut reusable  = std::collections::HashSet::new();
    let mut add = |position, size, allow|
    {
        let id = resources.insert(GraphResource::TransientBuffer(
                crate::backend::buffer::BufferDescriptor
                {
                    label: None,
                    size,
                    usage: wgpu::BufferUsages::STORAGE,
                },
            ));
        times
            .resources
            .insert(id, GraphResourceLifeTime::new(position));
        if allow
        {
            reusable.insert(id);
        }
        id
    };
    let a = add(0, 4, true);
    let b = add(0, 4, true);
    let c = add(1, 8, true);
    let d = add(2, 4, false);
    let e = add(3, 4, true);
    let f = add(4, 4, true);
    for _ in 0..4
    {
        let result = plan(&resources, &times, &reusable);
        assert_eq!(
            result.allocations,
            vec![vec![a, e, f], vec![b], vec![c], vec![d]]
        );
    }
}

#[test]
fn texture_compatibility_is_strict_except_labels_and_view_order()
{
    let d = wgpu::TextureDescriptor
    {
        label:           None,
        size:            wgpu::Extent3d::default(),
        dimension:       wgpu::TextureDimension::D2,
        format:          wgpu::TextureFormat::Rgba8Unorm,
        sample_count:    1,
        mip_level_count: 1,
        usage:           wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ],
    };
    let a     = GraphResource::TransientTexture(d.clone());
    let check = |other| compatible(&a, &GraphResource::TransientTexture(other));
    assert!(check(wgpu::TextureDescriptor {
        label: Some("other"),
        view_formats: &[
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Rgba8Unorm
        ],
        ..d.clone()
    }));
    assert!(!check(wgpu::TextureDescriptor {
        sample_count: 4,
        ..d.clone()
    }));
    assert!(!check(wgpu::TextureDescriptor {
        mip_level_count: 2,
        ..d.clone()
    }));
    assert!(!check(wgpu::TextureDescriptor {
        format: wgpu::TextureFormat::Bgra8Unorm,
        ..d.clone()
    }));
    assert!(!check(wgpu::TextureDescriptor {
        usage: wgpu::TextureUsages::COPY_SRC,
        ..d.clone()
    }));
    assert!(!check(wgpu::TextureDescriptor {
        size: wgpu::Extent3d { width: 4, ..d.size },
        ..d
    }));
}
