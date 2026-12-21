use core::fmt;
/// The rejected element remains owned by the caller.
#[derive(Debug, PartialEq, Eq)]
pub struct CapacityError<T>(pub T);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcquireError {
    pub requested: usize,
    pub remaining: usize,
}
impl fmt::Display for AcquireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "requested {} elements, {} remain",
            self.requested, self.remaining
        )
    }
}
impl std::error::Error for AcquireError {}
