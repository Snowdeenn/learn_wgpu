// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use velum::backend::pass::{PassError, RenderOperation};
use velum::{RenderData, Scene, SceneError, Velum, scene_renderer};

#[test]
fn render_data_keeps_instance_batches_independent()
{
    struct Position(u32);
    let mut data = RenderData::new();
    let first = data.insert(vec![Position(1)]);
    let second = data.insert(vec![Position(2)]);
    let labels = data.insert(vec![String::from("label")]);
    data.require_mut(first).unwrap()[0].0 = 9;
    assert_eq!(data.require(first).unwrap()[0].0, 9);
    assert_eq!(data.require(second).unwrap()[0].0, 2);
    assert_eq!(data.require(labels).unwrap()[0], "label");
}

#[test]
fn removed_instance_batches_stay_invalid_after_reinsertion()
{
    let mut data = RenderData::new();
    let old = data.insert(vec![1u32]);
    assert_eq!(data.remove(old), Some(vec![1]));
    assert!(data.remove(old).is_none());
    let new = data.insert(vec![2u32]);
    assert!(data.require(old).is_err());
    assert!(data.require_mut(old).is_err());
    assert!(data.remove(old).is_none());
    assert_eq!(data.require(new).unwrap(), &[2]);
}

#[test]
fn draw_sort_metadata_supports_default_depth_and_custom_order()
{
    use velum::backend::{
        DrawSortKey,
        InstanceSource, ObjectInstance, Geometry, Material, InstanceBinding,
    };

    struct DefaultObject;
    impl InstanceSource for DefaultObject
    {
        type Gpu = [f32; 4];
        fn binding() -> InstanceBinding
        {
            InstanceBinding::Storage
            {
                group:   3,
                binding: 7
            }
        }
        fn gpu_data(&self) -> Self::Gpu
        {
            bytemuck::Zeroable::zeroed()
        }
    }
    impl ObjectInstance for DefaultObject
    {
        fn geometry(&self) -> std::sync::Arc<Geometry>
        {
            panic!("Sorting does not resolve geometry")
        }
        fn material(&self) -> Material
        {
            panic!("Sorting does not resolve materials")
        }
    }
    assert_eq!(
        DefaultObject.sort_key(),
        DrawSortKey {
            draw_order: 0,
            depth: 0.0
        }
    );

    struct OrderedObject;
    impl InstanceSource for OrderedObject
    {
        type Gpu = [f32; 4];
        fn binding() -> InstanceBinding
        {
            InstanceBinding::Storage
            {
                group:   3,
                binding: 7
            }
        }
        fn gpu_data(&self) -> Self::Gpu
        {
            panic!("Custom keys bypass GPU conversion")
        }
    }
    impl ObjectInstance for OrderedObject
    {
        fn geometry(&self) -> std::sync::Arc<Geometry>
        {
            panic!("Sorting does not resolve geometry")
        }
        fn material(&self) -> Material
        {
            panic!("Sorting does not resolve materials")
        }
        fn sort_key(&self) -> DrawSortKey
        {
            DrawSortKey
            {
                draw_order: 10,
                depth:      0.75,
            }
        }
    }
    assert_eq!(
        OrderedObject.sort_key(),
        DrawSortKey {
            draw_order: 10,
            depth: 0.75
        }
    );
}

#[test]
fn global_resource_handles_support_ownership()
{
    use velum::backend::{bindings, buffer, pipeline, target, text, texture};
    fn owned<T: Clone + Send + Sync>()
    {
    }
    owned::<texture::TextureAsset>();
    owned::<texture::TextureView>();
    owned::<velum::backend::Geometry>();
    owned::<target::RenderTarget>();
    owned::<bindings::BindingSet>();
    owned::<text::TextResource>();
    owned::<text::TextBatch>();
    owned::<pipeline::RenderPipeline>();
    fn owns_allocation<T: Clone + Send + Sync>()
    {
    }
    owns_allocation::<buffer::Buffer<[f32; 4], buffer::Uniform>>();
}

fn empty_scene() -> Scene
{
    Scene
    {
        renderer: scene_renderer::renderer().build(),
        data:     RenderData::new(),
    }
}

#[test]
fn scene_selection_is_validated_and_preserves_state()
{
    let mut velum = Velum::new();
    let world     = velum.add_scene(empty_scene());
    let menu      = velum.add_scene(empty_scene());
    let value = velum
        .scene_mut(world)
        .unwrap()
        .data
        .insert(String::from("world"));
    velum.activate(world).unwrap();
    velum.remove_scene(menu).unwrap();
    assert!(matches!(
        velum.activate(menu),
        Err(SceneError::MissingScene(_))
    ));
    assert_eq!(velum.active_scene(), Some(world));
    assert_eq!(
        velum.scene(world).unwrap().data.require(value).unwrap(),
        "world"
    );
    velum.deactivate();
    assert_eq!(velum.active_scene(), None);
    velum.activate(world).unwrap();
    velum.remove_scene(world).unwrap();
    assert_eq!(velum.active_scene(), None);
    assert!(velum.remove_scene(world).is_none());
}

#[test]
fn typed_inputs_are_independent_and_missing_inputs_are_diagnostic()
{
    let mut data = RenderData::new();
    let first    = data.insert(String::from("first"));
    let second   = data.insert(String::from("second"));
    data.require_mut(first).unwrap().push('!');
    assert_eq!(data.require(second).unwrap(), "second");
    assert_eq!(data.remove(first).unwrap(), "first!");
    assert!(data.remove(first).is_none());
    let replacement = data.insert(String::from("replacement"));
    let error       = data.require(first).unwrap_err();
    assert!(error.expected_type.contains("String"));
    assert!(!error.handle.is_empty());
    let error: PassError = error.into();
    assert!(std::error::Error::source(&error).is_some());
    assert_eq!(data.require(replacement).unwrap(), "replacement");
}

// Compile the custom-operation and pass API as an external consumer.
struct CustomOperation;
impl RenderOperation for CustomOperation
{
    fn execute(&mut self, _: &mut velum::backend::pass::RenderPass<'_>, _: &mut RenderData,) -> Result<(), PassError>
    {
        Ok(())
    }
}

#[test]
fn renderer_builder_accepts_backend_passes()
{
    let mut builder = scene_renderer::renderer();
    let pass = builder.add_pass(velum::backend::pass::render(
            Some("Public API scene"),
            velum::backend::pass::PassTarget::Surface,
            wgpu::LoadOp::Load,
            CustomOperation,
        ));
    let mut renderer = builder.build();
    renderer.deactivate_pass(pass);
    renderer.activate_pass(pass);
}
