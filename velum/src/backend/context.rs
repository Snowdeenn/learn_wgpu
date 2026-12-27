// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Initialisation et accès aux devices et queues GPU.
//!
//! Contexts are explicit, independently owned GPU connections. Cloning a context
//! shares its device and queue. Resource handles retain their connection;
//! never mix resources from different devices.

use std::sync::Arc;

use std::sync::Mutex;

#[cfg(feature = "profiling")]
use crate::profiling::{ContextProfiling, create_context_profiling};

/// Connexion partageable au GPU, sans stockage de ressources.
#[derive(Debug, Clone)]
pub struct Context
{
    pub(crate) inner: Arc<ContextInner>,
}

#[doc(hidden)]
#[derive(Debug)]
pub struct ContextInner
{
    #[cfg(feature="profiling-metrics")]
    pub(super) allocators:Mutex<Vec<std::sync::Weak<std::sync::RwLock<super::buffer::BufferArena>>>>,
    #[cfg(feature = "profiling-gpu")]
    pub(crate) gpu:     crate::profiling::gpu::GpuProfilingState,
    pub(crate) uploads: Mutex<super::report::UploadPeriod>,
    pub device:         wgpu::Device,
    pub queue:          wgpu::Queue,
    #[cfg(feature = "profiling")]
    pub(crate) profiling: Mutex<ContextProfiling>,
}

impl std::ops::Deref for Context
{
    type Target = ContextInner;
    fn deref(&self) -> &ContextInner
    {
        &self.inner
    }
}

/// Sélectionne automatiquement un adaptateur et crée une connexion GPU indépendante.
pub async fn init() -> Result<Context, InitError>
{
    let instance = wgpu::Instance::default();
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .map_err(InitError::Adapter)?;
    create(&adapter, &wgpu::DeviceDescriptor::default())
        .await
        .map_err(InitError::Device)
}

/// Crée une connexion GPU avec l’adaptateur et le descripteur fournis.
pub async fn create(
    adapter: &wgpu::Adapter,
    descriptor: &wgpu::DeviceDescriptor<'_>,
) -> Result<Context, wgpu::RequestDeviceError>
{
    #[cfg(feature = "profiling-gpu")]
    let descriptor = &wgpu::DeviceDescriptor
    {
        required_features: crate::profiling::gpu::device_features(
            descriptor.required_features,
            adapter.features(),
            crate::profiling::gpu::GpuProfilingLevel::Detailed,
        ),
        ..descriptor.clone()
    };
    let (device, queue) = adapter.request_device(descriptor).await?;
    Ok(from_raw(device, queue))
}

/// Importe une connexion GPU existante.
/// Le device et la queue doivent provenir du même appel à `request_device`.
pub fn from_raw(device: wgpu::Device, queue: wgpu::Queue) -> Context
{
    Context::from_device(device, queue)
}

impl Context
{
    pub fn device(&self) -> &wgpu::Device
    {
        &self.inner.device
    }

    pub fn queue(&self) -> &wgpu::Queue
    {
        &self.inner.queue
    }

    /// Les deux handles doivent provenir du même device.

    pub fn from_device(device: wgpu::Device, queue: wgpu::Queue) -> Self
    {
        Self
        {
            inner: Arc::new(ContextInner
                {
                    #[cfg(feature = "profiling-gpu")]
                    gpu: crate::profiling::gpu::state(&device, &queue),
                    #[cfg(feature="profiling-metrics")]
                    allocators:Default::default(),
                    device,
                    queue,
                    uploads: Mutex::default(),
                    #[cfg(feature = "profiling")]
                    profiling: Mutex::new(create_context_profiling(64)),
                }),
        }
    }

    pub fn same_device(&self, other: &Self) -> bool
    {
        if Arc::ptr_eq(&self.inner, &other.inner)
        {
            return true;
        }
        // wgpu's native equality compares IDs scoped to an Instance. Distinct
        // instances may allocate identical IDs, so compare the retained HAL device.
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(same) = same_hal_device::<wgpu::hal::api::Noop>(&self.device, &other.device)
            {
                return same;
            }
            #[cfg(any(
                target_os = "linux",
                target_os = "windows",
                target_os = "android",
                target_os = "freebsd"
            ))]
            if let Some(same) = same_hal_device::<wgpu::hal::api::Vulkan>(&self.device, &other.device)
            {
                return same;
            }
            #[cfg(not(any(target_os = "macos", target_os = "ios")))]
            if let Some(same) = same_hal_device::<wgpu::hal::api::Gles>(&self.device, &other.device)
            {
                return same;
            }
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            if let Some(same) = same_hal_device::<wgpu::hal::api::Metal>(&self.device, &other.device)
            {
                return same;
            }
            #[cfg(target_os = "windows")]
            if let Some(same) = same_hal_device::<wgpu::hal::api::Dx12>(&self.device, &other.device)
            {
                return same;
            }
            false
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.device == other.device
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn same_hal_device<A: wgpu::hal::Api>(left: &wgpu::Device, right: &wgpu::Device) -> Option<bool>
{
    // SAFETY: Both guards only borrow the HAL devices. We compare addresses
    // without modifying, destroying, or submitting work through either handle.
    let (left, right) = unsafe
    {
        (left.as_hal::<A>()?, right.as_hal::<A>()?)
    };
    Some(std::ptr::eq(&*left, &*right))
}

#[derive(Debug)]
pub enum InitError
{
    Adapter(wgpu::RequestAdapterError),
    Device(wgpu::RequestDeviceError),
}

impl std::fmt::Display for InitError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::Adapter(error) => write!(f, "Adapter selection failed: {error}"),
            Self::Device(error)  => write!(f, "Device creation failed: {error}"),
        }
    }
}

impl std::error::Error for InitError
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)>
    {
        match self
        {
            Self::Adapter(error) => Some(error),
            Self::Device(error)  => Some(error),
        }
    }
}
