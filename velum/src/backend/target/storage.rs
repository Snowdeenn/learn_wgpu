use crate::core::OwnedResource;
use crate::core::ResourceHandle;
use std::sync::{Arc, OnceLock, RwLock};

use new_collection::{Arena, Id};

use super::{RenderTarget, RenderTargetDescriptor, TargetSize, create_target};

type RenderTargetStorage = Arena<(Option<crate::backend::context::ContextId>, Arc<RenderTarget>), RenderTarget>;
pub type RenderTargetId = Id<RenderTarget>;

impl ResourceHandle for RenderTargetId {
    fn release(self) {
        remove(self);
    }
}

static STORAGE: OnceLock<RwLock<RenderTargetStorage>> = OnceLock::new();

fn storage() -> &'static RwLock<RenderTargetStorage> {
    STORAGE.get_or_init(|| RwLock::new(RenderTargetStorage::new()))
}

pub fn register(context_id: Option<crate::backend::context::ContextId>, descriptor: RenderTargetDescriptor) -> OwnedResource<RenderTargetId> {
    let target = Arc::new(create_target(&crate::backend::context::context(context_id), &descriptor).expect("Invalid render target"));
    OwnedResource::new(storage().write().unwrap().insert((context_id, target)))
}

/// Shared target handle; observes subsequent resizes even after registry removal.
/// The storage lock is released before the caller uses any GPU resources.
pub fn get(id: RenderTargetId) -> Option<Arc<RenderTarget>> {
    storage().read().unwrap().get(id).map(|(_, target)| target.clone())
}

#[allow(
    dead_code,
    reason = "API du moteur conservee pour les autres scenes et modules."
)]
pub fn remove(id: RenderTargetId) -> bool {
    let mut targets = storage().write().unwrap();
    if targets.get(id).is_none() {
        return false;
    }
    targets.remove(id).is_some()
}

/// Fixed targets and zero-sized windows are left unchanged.
pub fn resize_window_targets(context_id: Option<crate::backend::context::ContextId>, [width, height]: [u32; 2]) {
    if width == 0 || height == 0 {
        return;
    }
    let targets: Vec<_> = storage().read().unwrap().iter().cloned().collect();
    for (registered_context, target) in targets {
        if registered_context == context_id
            && matches!(target.size_policy(), TargetSize::Window { .. })
            && target.size() != [width, height]
        {
            super::resize(&target, width, height).expect("Unable to resize render target");
        }
    }
}
