use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EncoderId(u64);



static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
static NEXT_FRAME:   AtomicU64 = AtomicU64::new(1);
static NEXT_ENCODER: AtomicU64 = AtomicU64::new(1);

fn next_id(counter: &AtomicU64) -> u64
{
    counter.fetch_add(1, Ordering::Relaxed)
}

pub(crate) fn next_session_id() -> SessionId
{
    SessionId(next_id(&NEXT_SESSION))
}

pub(crate) fn next_frame_id() -> FrameId
{
    FrameId(next_id(&NEXT_FRAME))
}

pub(crate) fn next_encoder_id() -> EncoderId
{
    EncoderId(next_id(&NEXT_ENCODER))
}
