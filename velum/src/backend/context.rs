// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Initialisation et accès aux devices et queues GPU.
//!
//! `None` sélectionne le contexte par défaut ; un `ContextId` désigne un contexte
//! explicite. Initialiser le contexte par défaut une seule fois. Ne pas mélanger
//! des ressources de devices différents et garder le propriétaire du contexte
//! pendant la création et la résolution de ses ressources.

use new_collection::{Arena, Id};
use std::sync::{Arc, OnceLock, RwLock};

use crate::{OwnedResource, ResourceHandle};

/// Connexion partageable au GPU, sans stockage de ressources.
#[derive(Debug, Clone)]
pub struct Context
{
    inner: Arc<ContextInner>,
}

#[doc(hidden)]
#[derive(Debug)]
pub struct ContextInner
{
    pub device: wgpu::Device,
    pub queue:  wgpu::Queue,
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
                    device,
                    queue
                })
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
            #[cfg(any(target_os = "linux", target_os = "windows", target_os = "android", target_os = "freebsd"))]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContextId
{
    raw: Id<Arc<Context>>,
    uid: u64,
}

impl ResourceHandle for ContextId
{
    fn release(self)
    {
        remove(self);
    }
}

pub fn next_id() -> u64
{
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

static DEFAULT_CONTEXT: OnceLock<Arc<Context>>                = OnceLock::new();
static CONTEXTS:        OnceLock<RwLock<Arena<Arc<Context>>>> = OnceLock::new();

impl Context
{
    pub fn new(adapter: &wgpu::Adapter) -> Result<Self, InitError>
    {

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor
                {
                    label:           Some("Main device"),
                    required_limits: adapter.limits(),
                    #[cfg(debug_assertions)]
                    required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
                    ..Default::default()
                }))
            .map_err(InitError::Device)?;

        Ok(Self::from_device(device, queue))
    }
}

/// Initializes the backend's default context.
pub fn init_with_adapter(adapter: &wgpu::Adapter) -> Result<(), InitError>
{
    if DEFAULT_CONTEXT.get().is_some()
    {
        return Err(InitError::AlreadyInitialized);
    }
    DEFAULT_CONTEXT
        .set(Arc::new(Context::new(adapter)?))
        .map_err(|_| InitError::AlreadyInitialized)
}

/// Adopt an application GPU, preserving its existing surface and event loop.
pub fn init_from(device: wgpu::Device, queue: wgpu::Queue) -> Result<(), InitError>
{
    DEFAULT_CONTEXT
        .set(Arc::new(Context::from_device(device, queue)))
        .map_err(|_| InitError::AlreadyInitialized)
}

fn contexts() -> &'static RwLock<Arena<Arc<Context>>>
{
    CONTEXTS.get_or_init(|| RwLock::new(Arena::new()))
}

pub fn create_registered(adapter: &wgpu::Adapter) -> Result<OwnedResource<ContextId>, InitError>
{
    let new_context = Context::new(adapter)?;
    let raw =
    {
        let mut ctxs = contexts().write().unwrap();
        ctxs.insert(Arc::new(new_context))
    };

    Ok(OwnedResource::new(ContextId
            {
                raw,
                uid: next_id(),
            }))
}

/// Registers an application-owned device/queue pair (for incremental integrations).
/// Both handles must come from the same device.
pub fn register(device: wgpu::Device, queue: wgpu::Queue) -> OwnedResource<ContextId>
{
    let raw = contexts()
        .write()
        .unwrap()
        .insert(Arc::new(Context::from_device(device, queue)));
    OwnedResource::new(ContextId
        {
            raw,
            uid: next_id(),
        })
}

/// Fallible counterpart used by the described rendering API.
pub fn try_context(id: Option<ContextId>) -> Option<Arc<Context>>
{
    match id
    {
        None     => DEFAULT_CONTEXT.get().cloned(),
        Some(id) => contexts().read().unwrap().get(id.raw).cloned(),
    }
}

pub fn remove(id: ContextId) -> Option<Arc<Context>>
{
    let mut contexts = contexts().write().unwrap();
    contexts.get(id.raw)?;
    contexts.remove(id.raw)
}

#[derive(Debug)]
pub enum InitError
{
    Adapter(wgpu::RequestAdapterError),
    Device(wgpu::RequestDeviceError),
    AlreadyInitialized,
}

impl std::fmt::Display for InitError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::Adapter(error)     => write!(f, "Adapter selection failed: {error}"),
            Self::Device(error)      => write!(f, "Device creation failed: {error}"),
            Self::AlreadyInitialized => f.write_str("Default context already initialized"),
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
            _                    => None,
        }
    }
}

pub fn context(id: Option<ContextId>) -> Arc<Context>
{
    match id
    {
        None => Arc::clone(DEFAULT_CONTEXT.get().expect("Default context is not init")),
        Some(id) =>
        {
            let ctxs = contexts().read().unwrap();
            Arc::clone(
                ctxs
                    .get(id.raw)
                    .expect("Invalid ContextId: context missing or removed"),
            )
        }
    }
}

pub fn device(id: Option<ContextId>) -> wgpu::Device
{
    context(id).device.clone()
}

pub fn queue(id: Option<ContextId>) -> wgpu::Queue
{
    context(id).queue.clone()
}
