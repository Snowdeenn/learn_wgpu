use glam::Vec2;
use velum::backend::transform::{Transform2d, d2};
use velum::standard;
use crate::backend::{self, instances::Instance};

pub struct Dummy
{
    pub geometry:  std::sync::Arc<backend::Geometry>,
    pub color:     [f32; 4],
    pub transform: Transform2d,
    pub sprite:    backend::Sprite,
}

impl backend::InstanceSource for Dummy
{
    type Gpu = standard::mesh::MeshInstance;
    fn gpu_data(&self) -> Self::Gpu
    {
        self.render_instance()
    }
    fn binding() -> backend::InstanceBinding
    {
        standard::Slots::default().instance_binding()
    }
}

impl Dummy
{
    fn render_instance(&self) -> standard::mesh::MeshInstance
    {
        let ground = d2::transform_point(&self.transform, Vec2::new(0.0, 0.5));
        standard::mesh::MeshInstance
        {
            color:    self.color,
            offset:   self.transform.translation.to_array(),
            scale:    self.transform.scale.to_array(),
            rotation: self.transform.rotation,
            depth:    backend::depth::depth_from_ground_y(ground.y, -10_000.0, 10_000.0),
            _padding: [0; 2],
        }
    }
}

impl backend::SpriteInstance for Dummy
{
    fn sort_key(&self) -> backend::DrawSortKey
    {
        backend::DrawSortKey
        {
            depth: backend::InstanceSource::gpu_data(self).depth,
            ..Default::default()
        }
    }

    fn sprite(&self) -> &backend::Sprite
    {
        &self.sprite
    }

    fn sprite_mut(&mut self) -> &mut backend::Sprite
    {
        &mut self.sprite
    }
}

impl Instance for Dummy
{
}

impl backend::instances::ResolvedInstanceSource<backend::sprite::ResolvedSprite> for Dummy
{
    type Gpu = standard::sprite::SpriteInstance;
    fn gpu_data(&self, resolved: &backend::sprite::ResolvedSprite) -> Self::Gpu
    {
        let mesh = backend::InstanceSource::gpu_data(self);
        Self::Gpu
        {
            color:    mesh.color,
            offset:   mesh.offset,
            scale:    mesh.scale,
            rotation: mesh.rotation,
            depth:    mesh.depth,
            uv_min:   resolved.uv_min,
            uv_max:   resolved.uv_max,
            _padding: [0; 2],
        }
    }
    fn binding() -> backend::InstanceBinding
    {
        standard::Slots.instance_binding()
    }
}

pub struct ArrayDummy<'a>(pub &'a Dummy);
impl backend::instances::ResolvedInstanceSource<backend::sprite::ResolvedSprite> for ArrayDummy<'_>
{
    type Gpu = standard::sprite_array::SpriteArrayInstance;
    fn gpu_data(&self, resolved: &backend::sprite::ResolvedSprite) -> Self::Gpu
    {
        let mesh = backend::InstanceSource::gpu_data(self.0);
        Self::Gpu
        {
            color:    mesh.color,
            offset:   mesh.offset,
            scale:    mesh.scale,
            rotation: mesh.rotation,
            depth:    mesh.depth,
            layer:    resolved.layer,
            _padding: 0,
        }
    }
    fn binding() -> backend::InstanceBinding
    {
        standard::Slots.instance_binding()
    }
}
