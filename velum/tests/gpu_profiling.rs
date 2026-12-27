#![cfg(feature = "profiling-gpu")]
use GpuProfilingLevel::*;
use velum::{
    backend::{
        context::{self, Context},
        encoder::{CommandEncoder, submit, submit_all},
        renderer::OffscreenFrame,
    },
    profiling::{self as p, ProfilingConfig, gpu::*},
};
fn profiling_test_view(context: &velum::backend::context::Context) -> wgpu::TextureView
{
    context
        .device()
        .create_texture(&wgpu::TextureDescriptor
        {
            label: None,
            size: wgpu::Extent3d
            {
                width:                 1,
                height:                1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count:    1,
            dimension:       wgpu::TextureDimension::D2,
            format:          wgpu::TextureFormat::Rgba8Unorm,
            usage:           wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats:    &[],
        })
        .create_view(&Default::default())
}

fn config() -> ProfilingConfig
{
    ProfilingConfig
    {
        gpu: GpuProfilingConfig
        {
            level: Detailed,
            ..Default::default()
        },
        ..ProfilingConfig::DISABLED
    }
}
fn frame(c: &Context) -> OffscreenFrame
{
    OffscreenFrame::new(c, profiling_test_view(c)).unwrap()
}
fn compute(e: &mut CommandEncoder)
{
    drop(e.begin_compute_pass(&Default::default()));
}
#[test]
fn levels_and_limits()
{
    use wgpu::Features as F;
    let mut supported = F::empty();
    for (f, l) in [
        (F::empty(), Disabled),
        (F::TIMESTAMP_QUERY, Passes),
        (F::TIMESTAMP_QUERY_INSIDE_ENCODERS, Encoders),
        (F::TIMESTAMP_QUERY_INSIDE_PASSES, Detailed),
    ]
    {
        supported |= f;
        assert_eq!(effective_level(Detailed, capabilities(supported)), l);
        assert_eq!(
            device_features(F::TEXTURE_COMPRESSION_BC, supported, Detailed),
            F::TEXTURE_COMPRESSION_BC | supported
        );
    }
    for n in [0, 1, 3, 4097, u32::MAX]
    {
        assert!(!valid_config(GpuProfilingConfig {
            queries_per_block: n,
            ..Default::default()
        }));
    }
    assert!(!valid_config(GpuProfilingConfig {
        max_pending_submissions: 0,
        ..Default::default()
    }));
    assert!(!valid_config(GpuProfilingConfig {
        max_query_blocks: 0,
        ..Default::default()
    }));
    assert_eq!(
        duration(4, 9, 2.),
        Some(std::time::Duration::from_nanos(10))
    );
    for period in [0., -1., f32::INFINITY, f32::NAN, f32::MAX]
    {
        assert_eq!(duration(0, u64::MAX, period), None);
    }
    assert_eq!(duration(9, 8, 1.), None);
}
#[test]
fn unsupported_preserves_frame_and_reconfiguration()
{
    let (d, q) = wgpu::Device::noop(&Default::default());
    let c      = Context::from_device(d, q);
    p::configure(&c, config()).unwrap();
    let f = frame(&c);
    assert!(p::disable(&c).is_err());
    f.finish();
    let profile = p::pop_completed_frame(&c).unwrap().unwrap();
    assert_eq!(profile.gpu.status, GpuFrameStatus::Unsupported);
    p::disable(&c).unwrap();
    assert!(frame(&c).profiling_context().is_none());
    let mut invalid = config();
    invalid.gpu.queries_per_block = 3;
    assert_eq!(
        p::configure(&c, invalid),
        Err(p::ProfilingConfigError::InvalidGpuConfig)
    );
    p::configure(
        &c,
        ProfilingConfig
        {
            metrics: true,
            ..ProfilingConfig::DISABLED
        },
    )
        .unwrap();
    frame(&c).finish();
    assert_eq!(
        p::pop_completed_frame(&c).unwrap().unwrap().gpu.status,
        GpuFrameStatus::Disabled
    );
}
fn wait(c: &Context)
{
    c
        .device()
        .poll(wgpu::PollType::Wait
        {
            submission_index: None,
            timeout:          Some(std::time::Duration::from_secs(10)),
        })
        .unwrap();
    poll(c);
}
#[test]
#[ignore = "requires a timestamp-capable native adapter"]
fn native_gpu() {
    let instance = wgpu::Instance::default();
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
        eprintln!("SKIP no adapter");
        return;
    };
    if !capabilities(adapter.features()).timestamp_queries {
        eprintln!("SKIP no timestamp queries");
        return;
    }
    let c = pollster::block_on(context::create(&adapter, &Default::default())).unwrap();
    eprintln!(
        "GPU {:?} {:?}",
        adapter.get_info().name,
        device_capabilities(&c)
    );
    let mut cfg = config();
    cfg.gpu.queries_per_block = 2;
    cfg.cpu = cfg!(feature = "profiling-cpu");
    cfg.metrics = cfg!(feature = "profiling-metrics");
    p::configure(&c, cfg).unwrap();
    assert_eq!(
        effective_config(&c).unwrap().level,
        effective_level(Detailed, device_capabilities(&c))
    );
    let mut a = frame(&c);
    let mut b = frame(&c);
    let aid = a.profiling_context().unwrap().frame().unwrap();
    let bid = b.profiling_context().unwrap().frame().unwrap();
    let mut x = CommandEncoder::for_frame(a.render_parts().0, None);
    let mut y = CommandEncoder::for_frame(b.render_parts().0, None);
    let mut late = CommandEncoder::for_frame(a.render_parts().0, None);
    compute(&mut late);
    compute(&mut x);
    compute(&mut y);
    submit_all(&c, [x, y]).unwrap();
    let (e, v) = a.render_parts();
    let colors = [Some(wgpu::RenderPassColorAttachment {
        view: v,
        depth_slice: None,
        resolve_target: None,
        ops: Default::default(),
    })];
    let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &colors,
        ..Default::default()
    });
    render_scope(&mut pass, "inside", |_| {});
    drop(pass);
    let e = b.render_parts().0;
    encoder_scope(e, "custom", |_| {});
    let mut cp = e.begin_compute_pass(&Default::default());
    compute_scope(&mut cp, "compute inside", |_| {});
    drop(cp);
    #[cfg(feature = "profiling-metrics")]
    let clock = {
        use p::metrics::*;
        let clock = register_gauge::<OperationUnit>("test.gpu.boundary", "").unwrap();
        p::with_session(&c, || gauge::set(clock, operation(7)));
        clock
    };
    a.finish();
    b.finish();
    if cfg.cpu {
        p::complete_profiled_frame_cpu(&c, aid).unwrap();
        p::complete_profiled_frame_cpu(&c, bid).unwrap();
    }
    #[cfg(feature = "profiling-metrics")]
    p::with_session(&c, || {
        p::metrics::gauge::set(clock, p::metrics::operation(9))
    });
    wait(&c);
    assert_eq!(
        frame_status(&c, aid).unwrap(),
        Some(GpuFrameStatus::Pending)
    );
    let profiles = p::take_completed_frames(&c).unwrap();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].frame, bid);
    let bp = &profiles[0].gpu;
    assert_eq!(bp.status, GpuFrameStatus::Complete);
    assert_eq!(bp.encoders.len(), 2);
    submit(late.finish());
    wait(&c);
    let ap = p::pop_completed_frame(&c).unwrap().unwrap();
    assert_eq!(ap.frame, aid);
    #[cfg(feature = "profiling-metrics")]
    {
        use p::metrics::*;
        let captured = ap.metrics.as_ref().unwrap();
        assert_eq!(captured.gauge(clock).value(), Some(operation(7)));
        let builtin = builtin::catalog().unwrap();
        assert_eq!(
            captured.exact_counter(builtin.compute_passes),
            Some(operation(2))
        );
        assert_eq!(
            captured.exact_counter(builtin.render_passes),
            Some(operation(1))
        );
        assert!(
            captured
                .exact_counter(builtin.query_blocks_created)
                .unwrap()
                .value()
                > 0
        );
    }
    if cfg.cpu {
        assert_eq!(ap.cpu.status, p::CollectionStatus::Complete);
        assert!(!ap.cpu.threads.is_empty());
    }
    assert_eq!(ap.gpu.status, GpuFrameStatus::Complete);
    assert_eq!(ap.gpu.encoders.len(), 3);
    assert!(
        ap.gpu
            .encoders
            .iter()
            .any(|a| bp.encoders.iter().any(|b| a.submission == b.submission))
    );
    if effective_level(Detailed, device_capabilities(&c)) == Detailed {
        let render = ap
            .gpu
            .encoders
            .iter()
            .find(|e| e.scopes.len() == 2)
            .unwrap();
        assert_eq!(render.scopes[1].parent, Some(render.scopes[0].id));
    }
    assert_eq!(statistics(&c).in_use, 0);
    let created = statistics(&c).created;
    let mut old = CommandEncoder::new(&c, None);
    let session = old.profiling_context().unwrap().session();
    compute(&mut old);
    p::disable(&c).unwrap();
    submit(old.finish());
    wait(&c);
    assert_eq!(take_outside(&c)[0].context.session(), session);
    assert_eq!(statistics(&c).created, created);
    cfg.cpu = false;
    cfg.gpu.max_query_blocks = 2;
    cfg.gpu.max_pending_submissions = 1;
    p::configure(&c, cfg).unwrap();
    let mut a = frame(&c);
    let mut extra = CommandEncoder::for_frame(a.render_parts().0, None);
    compute(&mut extra);
    drop(extra.finish());
    let e = a.render_parts().0;
    compute(e);
    compute(e);
    compute(e);
    assert_eq!(statistics(&c).refused, 1);
    a.finish();
    wait(&c);
    let partial = p::pop_completed_frame(&c).unwrap().unwrap();
    assert_eq!(partial.gpu.status, GpuFrameStatus::Partial);
    assert_eq!(partial.gpu.abandoned, 1);
    let mut first = CommandEncoder::new(&c, None);
    compute(&mut first);
    submit(first.finish());
    let mut second = CommandEncoder::new(&c, None);
    compute(&mut second);
    submit(second.finish());
    assert_eq!(statistics(&c).saturated_submissions, 1);
    assert_eq!(statistics(&c).in_use, 2);
    wait(&c);
    assert_eq!(statistics(&c).in_use, 0);
    assert_eq!(take_outside(&c).len(), 2);
    let q = c.device().create_query_set(&wgpu::QuerySetDescriptor {
        label: None,
        count: 2,
        ty: wgpu::QueryType::Timestamp,
    });
    let mut user = CommandEncoder::new(&c, None);
    drop(user.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: None,
        timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
            query_set: &q,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: Some(1),
        }),
    }));
    submit(user.finish());
    assert!(take_outside(&c)[0].scopes.is_empty());
    let other = Context::from_device(c.device().clone(), c.queue().clone());
    p::configure(&other, cfg).unwrap();
    let mut z = CommandEncoder::new(&other, None);
    compute(&mut z);
    drop(z);
    assert_eq!(statistics(&other).available, 1);
    assert_eq!(statistics(&c).in_use, 0);
    drop(frame(&c));
    assert_eq!(
        p::pop_completed_frame(&c).unwrap().unwrap().outcome,
        velum::backend::report::FrameOutcome::Abandoned
    );
    eprintln!("EXECUTED native GPU assertions");
}
