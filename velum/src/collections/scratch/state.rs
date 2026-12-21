//! Session state and region initialization state are separate axes.
pub struct Writing;
pub struct Finished;
pub struct Uninitialized;
/// An initialized prefix of a bounded region; length may equal capacity.
pub struct PartiallyInitialized;
/// Exactly the static count is initialized.
pub struct Initialized;
