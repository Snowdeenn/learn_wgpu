use std::collections::HashMap;
use std::sync::{OnceLock, RwLock, Weak, Arc};
use crate::profiling::identity::SessionId;
use super::SessionInbox;

type SessionRegistry = HashMap<SessionId, Weak<SessionInbox>>;

static SESSIONS: OnceLock<RwLock<SessionRegistry>> = OnceLock::new();

fn sessions() -> &'static RwLock<SessionRegistry>
{
    SESSIONS.get_or_init(|| RwLock::new(SessionRegistry::new()))
}

pub(crate) fn register_session(id: SessionId, inbox: &Arc<SessionInbox>)
{
    let session = sessions();
    session.write().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id, Arc::downgrade(inbox));
}
pub(crate) fn unregister_session(id: SessionId)
{
    let session = sessions();
    session.write().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&id);
}
pub(crate) fn resolve_session(id: SessionId) -> Option<Arc<SessionInbox>>
{
    sessions().read().unwrap_or_else(std::sync::PoisonError::into_inner).get(&id).and_then(Weak::upgrade)
}
