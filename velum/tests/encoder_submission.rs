use std::sync::Arc;
use velum::backend::{
    context,
    encoder::{CommandEncoder, submit_all},
};

struct DestroyBufferOnDrop(wgpu::Buffer);

impl Drop for DestroyBufferOnDrop
{
    fn drop(&mut self)
    {
        self.0.destroy();
    }
}

fn context() -> context::Context
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    context::from_raw(device, queue)
}

#[test]
fn submit_all_retains_every_buffer_until_submission_and_then_releases_it()
{
    let gpu          = context();
    let mut encoders = Vec::new();
    let mut owners   = Vec::new();
    for _ in 0..3
    {
        let source = gpu
            .device()
            .create_buffer(&wgpu::BufferDescriptor
            {
                label:              None,
                size:               4,
                usage:              wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
        let destination = gpu
            .device()
            .create_buffer(&wgpu::BufferDescriptor
            {
                label:              None,
                size:               4,
                usage:              wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        let mut encoder = CommandEncoder::new(&gpu, None);
        encoder
            .encoder_mut()
            .copy_buffer_to_buffer(&source, 0, &destination, 0, 4);
        // Premature release destroys a buffer still needed by the submission,
        // causing wgpu validation to fail even with the noop backend.
        encoder.retention_mut().retain(DestroyBufferOnDrop(source));
        let owner = Arc::new(());
        owners.push(Arc::downgrade(&owner));
        encoder.retention_mut().retain(owner);
        encoders.push(encoder);
    }
    assert!(owners.iter().all(|owner| owner.upgrade().is_some()));
    submit_all(&gpu, encoders).unwrap();
    assert!(owners.iter().all(|owner| owner.upgrade().is_none()));
}

#[test]
fn submit_all_releases_retained_resources_when_a_device_is_incompatible()
{
    let gpu                 = context();
    let foreign             = context();
    let mut local_encoder   = CommandEncoder::new(&gpu, None);
    let mut foreign_encoder = CommandEncoder::new(&foreign, None);
    let owner               = Arc::new(());
    let weak                = Arc::downgrade(&owner);
    local_encoder.retention_mut().retain(owner.clone());
    foreign_encoder.retention_mut().retain(owner);

    assert!(submit_all(&gpu, [local_encoder, foreign_encoder]).is_err());
    assert!(weak.upgrade().is_none());
}

#[test]
fn submit_all_accepts_an_empty_batch()
{
    submit_all(&context(), []).unwrap();
}
