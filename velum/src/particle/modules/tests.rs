// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::*;
use crate::particle::modules::TestParticle;
use crate::particle::data::ParticleData;
use crate::particle::type_data::*;

fn particles(count: usize) -> ParticleData
{
    let mut data = ParticleData::new(count);
    for _ in 0..count
    {
        data.push_spawn_row();
    }
    data
}

fn init(module: &impl InitModule, data: &mut ParticleData)
{
    let len = data.len();
    module.init(data, 0..len);
}

fn update(module: &impl UpdateModule, data: &mut ParticleData, dt: f32)
{
    module.update(data, dt);
}

fn render(module: &impl RenderModule, data: &ParticleData) -> RenderModuleOutput
{
    let mut output = RenderModuleOutput::default();
    module.prepare(data, &mut output);
    output
}

fn close(a: f32, b: f32)
{
    assert!((a - b).abs() < 1e-5, "{a} != {b}");
}

#[test]
fn spawn_shapes_respect_volume_and_surface()
{
    let mut data = particles(512);
    for region in [SpawnRegion::Volume, SpawnRegion::Surface]
    {
        init(
            &InitPosition
            {
                shape: PositionShape::Circle
                {
                    center: [2.0, -1.0],
                    radius: 3.0,
                },
                region,
            },
            &mut data,
        );
        for Position(p) in data.data.column::<0>()
        {
            let radius = (p[0] - 2.0).hypot(p[1] + 1.0);
            assert!(radius <= 3.00001);
            if matches!(region, SpawnRegion::Surface)
            {
                close(radius, 3.0);
            }
        }
        init(
            &InitPosition
            {
                shape: PositionShape::Rectangle
                {
                    center:       [1.0, 2.0],
                    half_extents: [2.0, 4.0],
                },
                region,
            },
            &mut data,
        );
        for Position(p) in data.data.column::<0>()
        {
            let x = (p[0] - 1.0).abs();
            let y = (p[1] - 2.0).abs();
            assert!(x <= 2.00001 && y <= 4.00001);
            if matches!(region, SpawnRegion::Surface)
            {
                assert!((x - 2.0).abs() < 1e-5 || (y - 4.0).abs() < 1e-5);
            }
        }
    }
    init(
        &InitPosition
        {
            shape:  PositionShape::Point([7.0, 9.0]),
            region: SpawnRegion::Volume,
        },
        &mut data,
    );
    assert!(data.data.column::<0>().iter().all(|p| p.0 == [7.0, 9.0]));
    init(
        &InitPosition
        {
            shape: PositionShape::Rectangle
            {
                center:       [7.0, 9.0],
                half_extents: [0.0; 2],
            },
            region: SpawnRegion::Surface,
        },
        &mut data,
    );
    assert!(data.data.column::<0>().iter().all(|p| p.0 == [7.0, 9.0]));
}

#[test]
fn cone_velocity_stays_inside_sector_and_speed_bounds()
{
    let mut data = particles(512);
    init(
        &ConeVelocity
        {
            direction: 0.0,
            spread:    0.3,
            min_speed: 2.0,
            max_speed: 5.0,
        },
        &mut data,
    );
    for Velocity(v) in data.data.column::<2>()
    {
        assert!((2.0 - 1e-5..=5.0 + 1e-5).contains(&v[0].hypot(v[1])));
        assert!(v[1].atan2(v[0]).abs() <= 0.30001);
    }
    init(
        &ConeVelocity
        {
            direction: 0.0,
            spread:    0.0,
            min_speed: 2.0,
            max_speed: 2.0,
        },
        &mut data,
    );
    assert!(data.data.column::<2>().iter().all(|v| v.0 == [2.0, 0.0]));
}

#[test]
fn radial_velocity_handles_the_center_without_nan()
{
    let mut data = particles(2);
    data.data.column_mut::<0>().copy_from_slice(&[[4.0, 6.0], [1.0, 2.0]].map(Position));
    init(
        &RadialVelocity
        {
            center:    [1.0, 2.0],
            min_speed: 5.0,
            max_speed: 5.0,
        },
        &mut data,
    );
    assert!(data.data.column::<2>().iter().map(|value| value.0).eq([[3.0, 4.0], [0.0, 0.0]]));
}

#[test]
fn gravity_then_integration_and_rotation_follow_dt()
{
    let mut data = particles(1);
    update(
        &Gravity
        {
            acceleration: [0.0, -10.0],
        },
        &mut data,
        0.5,
    );
    update(&IntegratePosition, &mut data, 0.5);
    assert_eq!(data.data.column::<2>()[0].0, [0.0, -5.0]);
    assert_eq!(data.data.column::<0>()[0].0, [0.0, -2.5]);
    init(&InitRotation
        {
            min: 1.0,
            max: 1.0
        }, &mut data);
    init(
        &InitAngularVelocity
        {
            min: -2.0,
            max: -2.0,
        },
        &mut data,
    );
    update(&IntegrateRotation, &mut data, 0.25);
    close(data.data.column::<7>()[0].0, 0.5);
}

#[test]
fn drag_is_independent_of_step_partition_and_never_reverses_velocity()
{
    let mut whole = particles(1);
    let mut split = particles(1);
    whole.data.column_mut::<2>()[0].0 = [10.0, -8.0];
    split.data.column_mut::<2>()[0].0 = whole.data.column::<2>()[0].0;
    let drag = Drag
    {
        coefficient: 2.0
    };
    update(&drag, &mut whole, 1.0);
    for _ in 0..10
    {
        update(&drag, &mut split, 0.1);
    }
    close(whole.data.column::<2>()[0].0[0], split.data.column::<2>()[0].0[0]);
    close(whole.data.column::<2>()[0].0[1], split.data.column::<2>()[0].0[1]);
    update(&drag, &mut whole, 100.0);
    assert!(whole.data.column::<2>()[0].0[0] >= 0.0 && whole.data.column::<2>()[0].0[1] <= 0.0);
}

#[test]
fn attractor_handles_its_center_and_noise_is_spatially_continuous()
{
    let mut data = particles(3);
    data.data.column_mut::<0>().copy_from_slice(&[[0.0, 0.0], [3.0, 4.0], [3.00001, 4.00001]].map(Position));
    update(
        &Attractor
        {
            point:    [0.0; 2],
            strength: 5.0,
        },
        &mut data,
        1.0,
    );
    assert_eq!(data.data.column::<2>()[0].0, [0.0; 2]);
    assert_eq!(data.data.column::<2>()[1].0, [-3.0, -4.0]);
    data.data.column_mut::<2>().fill(Velocity([0.0; 2]));
    let noise = NoiseForce
    {
        strength:  1.0,
        frequency: 1.0,
        seed:      42,
    };
    update(&noise, &mut data, 1.0);
    let first: Vec<_> = data.data.column::<2>().iter().map(|value| value.0).collect();
    data.data.column_mut::<2>().fill(Velocity([0.0; 2]));
    update(&noise, &mut data, 1.0);
    assert!(data.data.column::<2>().iter().map(|value| value.0).eq(first));
    for axis in 0..2
    {
        close(data.data.column::<2>()[1].0[axis], data.data.column::<2>()[2].0[axis]);
        assert!(
            data.data.column::<2>()
                .iter()
                .all(|v| (-1.0..=1.0).contains(&v.0[axis]))
        );
    }
}

#[test]
fn plane_collision_projects_bounces_and_only_friction_on_impact()
{
    let mut data = particles(3);
    data.data.column_mut::<0>().copy_from_slice(&[[0.0, -2.0], [0.0, -1.0], [0.0, 1.0]].map(Position));
    data.data.column_mut::<2>().copy_from_slice(&[[4.0, -10.0], [4.0, 2.0], [4.0, -10.0]].map(Velocity));
    update(
        &PlaneCollision
        {
            point:       [0.0; 2],
            normal:      [0.0, 2.0],
            restitution: 0.5,
            friction:    0.25,
        },
        &mut data,
        1.0,
    );
    assert!(data.data.column::<0>().iter().map(|value| value.0).eq([[0.0, 0.0], [0.0, 0.0], [0.0, 1.0]]));
    assert!(data.data.column::<2>().iter().map(|value| value.0).eq([[3.0, 5.0], [4.0, 2.0], [4.0, -10.0]]));
}

#[test]
fn lifetime_curves_clamp_and_do_not_accumulate()
{
    let mut data = particles(4);
    data.data.column_mut::<5>().copy_from_slice(&[-1.0, 1.0, 3.0, 0.0].map(CurrLifetime));
    data.data.column_mut::<4>().copy_from_slice(&[2.0, 2.0, 2.0, 0.0].map(Lifetime));
    let color = ColorOverLifetime
    {
        start: [1.0; 4],
        end:   [0.0; 4],
    };
    let scale = ScaleOverLifetime
    {
        start: [2.0, 4.0],
        end:   [0.0, 0.0],
    };
    for _ in 0..2
    {
        update(&color, &mut data, 0.0);
        update(&scale, &mut data, 0.0);
        assert!(data.data.column::<6>().iter().map(|value| value.0).eq([[1.0; 4], [0.5; 4], [0.0; 4], [0.0; 4]]));
        assert!(data.data.column::<1>().iter().map(|value| value.0).eq([[2.0, 4.0], [1.0, 2.0], [0.0; 2], [0.0; 2]]));
    }
}

#[test]
fn animation_selects_layers_and_handles_empty_ranges()
{
    let mut data = particles(4);
    data.data.column_mut::<5>().copy_from_slice(&[0.0, 0.5, 1.0, 2.0].map(CurrLifetime));
    data.data.column_mut::<4>().fill(Lifetime(1.0));
    data.data.column_mut::<7>().fill(Rotation(0.7));
    let mut module = RenderAnimatedSprite
    {
        object: crate::particle::modules::test_object(),
        encode: crate::particle::modules::test_encode,
        layers: 4..8,
    };
    let output = render(&module, &mut data);
    assert_eq!(
        output
            .instances::<TestParticle>()
            .map(|s| s.render.layer)
            .collect::<Vec<_>>(),
        [4, 6, 7, 7]
    );
    for instance in output.instances::<TestParticle>()
    {
        close(instance.render.rotation, 0.7);
    }
    module.layers = 4..4;
    assert!(render(&module, &mut data).is_empty());
}

#[test]
fn geometry_encoder_receives_particle_rotation()
{
    let mut data = particles(1);
    data.data.column_mut::<7>()[0].0 = 1.2;
    data.data.column_mut::<0>()[0].0 = [10.0, 20.0];
    let module = RenderGeometry
    {
        object: crate::particle::modules::test_object(),
        encode: crate::particle::modules::test_encode,
    };
    let output = render(&module, &mut data);
    assert_eq!(output.instances::<TestParticle>().nth(0).unwrap().render.offset, [10.0, 20.0]);
    close(output.instances::<TestParticle>().nth(0).unwrap().render.rotation, 1.2);
}

#[test]
fn trail_uses_recent_segments_with_correct_midpoint_length_and_angle()
{
    let mut data = particles(1);
    data.data.column_mut::<9>()[0].0.extend([[0.0, 0.0], [3.0, 0.0], [3.0, 4.0]]);
    let module = RenderTrail
    {
        object:     crate::particle::modules::test_object(),
        encode:     crate::particle::modules::test_encode,
        max_points: 2,
        width:      0.5,
    };
    let output = render(&module, &mut data);
    assert_eq!(output.len(), 1);
    assert_eq!(output.instances::<TestParticle>().nth(0).unwrap().render.offset, [3.0, 2.0]);
    assert_eq!(output.instances::<TestParticle>().nth(0).unwrap().render.scale, [4.0, 0.5]);
    close(
        output.instances::<TestParticle>().nth(0).unwrap().render.rotation,
        std::f32::consts::FRAC_PI_2,
    );
    assert_eq!(render(&module, &mut data).len(), 1);
    assert_eq!(data.data.column::<9>()[0].0.len(), 3);
}

#[test]
fn growing_and_clearing_particle_data_updates_all_columns()
{
    let mut data = particles(1);
    data.push_spawn_row();
    data.push_spawn_row();
    init(&InitRotation
        {
            min: 2.0,
            max: 2.0
        }, &mut data);
    assert!(data.data.column::<7>().iter().map(|value| value.0).eq([2.0; 3]));
    assert_eq!(data.data.column::<8>().len(), 3);
    assert_eq!(data.data.column::<9>().len(), 3);
    data.data.clear();
    assert!(data.data.column::<7>().is_empty() && data.data.column::<8>().is_empty() && data.data.column::<9>().is_empty());
}

#[test]
fn extracted_objects_keep_material_geometry_and_sorting_when_submitted()
{
    use crate::backend::{PhaseId, RenderPhase, SortPolicy};
    let mut data = particles(2);
    data.data.column_mut::<0>().copy_from_slice(&[[1.0, 2.0], [3.0, 4.0]].map(Position));
    let mut first = test_object();
    first.sort_key.draw_order = 12;
    first.sort_key.depth      = 2.0;
    let second = test_object();
    let mut output = render(&RenderGeometry
        {
            object: first.clone(),
            encode: test_encode
        }, &mut data);
    output.instances_mut::<TestParticle>().nth(0).unwrap().object.sort_key.depth = 5.0;
    output.instances_mut::<TestParticle>().nth(1).unwrap().object                = second.clone();
    let binding = crate::backend::InstanceBinding::Storage
    {
        group:   0,
        binding: 0
    };
    let mut phase = RenderPhase::new(PhaseId::TRANSPARENT, SortPolicy::PreserveOrder);
    output.submit(&mut phase).unwrap();
    let objects = phase.objects();
    assert_eq!(objects.len(), 2);
    for (index, template) in [&first, &second].into_iter().enumerate()
    {
        let object = &objects[index];
        assert!(std::sync::Arc::ptr_eq(&object.geometry, &template.geometry));
        assert!(object.material.same_material(&template.material));
        assert_eq!(object.phase, PhaseId::TRANSPARENT);
        assert_eq!(object.instances, index as u32..index as u32 + 1);
        assert_eq!(object.instance_stream.as_ref().unwrap().binding(), &binding);
    }
    assert_eq!(objects[0].sort_key.draw_order, 12);
    assert_eq!(objects[0].sort_key.depth, 5.0);
    assert_eq!(output.instances::<TestParticle>().nth(0).unwrap().object.sort_key.depth, 5.0);
    assert_eq!(output.instances::<TestParticle>().nth(0).unwrap().render.offset, [1.0, 2.0]);
}

#[test]
fn custom_gpu_payloads_keep_their_layout_binding_and_insertion_order()
{
    use crate::backend::{GpuInstance, InstanceBinding, PhaseId, RenderPhase, SortPolicy};
    use crate::backend::instances::Instance;
    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct Position { xy: [f32; 2] }
    impl Instance for Position
    {
    }
    impl GpuInstance for Position
    {
        fn binding() -> InstanceBinding
        {
            InstanceBinding::Storage
            {
                group:   3,
                binding: 2
            }
        }
    }
    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct Tint { rgba: [f32; 4] }
    impl Instance for Tint
    {
    }
    impl GpuInstance for Tint
    {
        fn binding() -> InstanceBinding
        {
            InstanceBinding::Storage
            {
                group:   4,
                binding: 0
            }
        }
    }
    let mut output = RenderModuleOutput::default();
    let template   = test_object();
    for (depth, position) in [(1.0, [1.0, 2.0]), (2.0, [3.0, 4.0])]
    {
        let mut object = template.clone();
        object.sort_key.depth = depth;
        output.push(ParticleRenderInstance
            {
                render: Position
                {
                    xy: position
                },
                object
            });
    }
    let mut object = template.clone();
    object.sort_key.depth = 3.0;
    output.push(ParticleRenderInstance
        {
            render: Tint
            {
                rgba: [0.5; 4]
            },
            object
        });
    let mut object = template.clone();
    object.sort_key.depth = 4.0;
    output.push(ParticleRenderInstance
        {
            render: Position
            {
                xy: [5.0, 6.0]
            },
            object
        });
    assert_eq!(output.len(), 4);
    assert_eq!(output.instances::<Position>().map(|i| i.render.xy).collect::<Vec<_>>(),
        [[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]]);
    assert_eq!(output.instances::<Tint>().count(), 1);
    let mut phase = RenderPhase::new(PhaseId::TRANSPARENT, SortPolicy::PreserveOrder);
    output.submit(&mut phase).unwrap();
    assert_eq!(phase.objects().iter().map(|o| o.sort_key.depth).collect::<Vec<_>>(), [1.0, 2.0, 3.0, 4.0]);
    for (index, object) in phase.objects().iter().enumerate()
    {
        let stream = object.instance_stream.as_ref().unwrap();
        let (stride, binding) = if index == 2
        {
            (16, Tint::binding())
        }
        else
        {
            (8, Position::binding())
        };
        assert_eq!(stream.stride, stride);
        assert_eq!(stream.binding(), &binding);
    }
    assert_eq!(phase.objects()[0].instances, 0..1);
    assert_eq!(phase.objects()[1].instances, 1..2);
    assert_eq!(phase.objects()[3].instances, 0..1);
    output.clear();
    assert!(output.is_empty());
    assert_eq!(output.instances::<Position>().count(), 0);
}

#[test]
fn builtin_extractors_encode_custom_gpu_data_without_the_standard_layout()
{
    use crate::backend::{GpuInstance, InstanceBinding};
    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct Compact { values: [f32; 2] }
    impl crate::backend::instances::Instance for Compact
    {
    }
    impl GpuInstance for Compact
    {
        fn binding() -> InstanceBinding
        {
            InstanceBinding::Storage
            {
                group:   3,
                binding: 1
            }
        }
    }
    let mut data = particles(1);
    data.data.column_mut::<0>()[0].0 = [10.0, 20.0];
    data.data.column_mut::<7>()[0].0 = 0.75;
    data.data.column_mut::<5>()[0].0 = 0.5;
    data.data.column_mut::<4>()[0].0 = 1.0;
    data.data.column_mut::<9>()[0].0.extend([[0.0, 0.0], [3.0, 4.0]]);
    let bias = 2.0;
    let geometry = RenderGeometry
    {
        object: test_object(),
        encode: move |sample: ParticleSample| Compact
        {
            values: [sample.position[0] + bias, sample.rotation]
        },
    };
    let output = render(&geometry, &mut data);
    assert_eq!(output.instances::<Compact>().next().unwrap().render.values, [12.0, 0.75]);
    assert_eq!(output.instances::<TestParticle>().count(), 0);

    let animation = RenderAnimatedSprite
    {
        object: test_object(),
        layers: 4..8,
        encode: |sample: ParticleSample| Compact
        {
            values: [sample.layer as f32, sample.rotation]
        },
    };
    let output = render(&animation, &mut data);
    assert_eq!(output.instances::<Compact>().next().unwrap().render.values, [6.0, 0.75]);

    let trail = RenderTrail
    {
        object:     test_object(),
        max_points: 2,
        width:      0.5,
        encode: |sample: ParticleSample| Compact
        {
            values: [sample.scale[0], sample.rotation]
        },
    };
    let output = render(&trail, &mut data);
    let values = output.instances::<Compact>().next().unwrap().render.values;
    close(values[0], 5.0);
    close(values[1], 4.0_f32.atan2(3.0));
    assert_eq!(std::mem::size_of::<Compact>(), 8);
}
