use core::fmt;
/// The rejected element remains owned by the caller.
#[derive(Debug, PartialEq, Eq)]
pub struct CapacityError<T>(pub T);

impl<T> fmt::Display for CapacityError<T>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        f.write_str("scratch workspace capacity exceeded")
    }
}

impl<T: fmt::Debug> std::error::Error for CapacityError<T>
{
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcquireError
{
    pub requested: usize,
    pub remaining: usize,
}
impl fmt::Display for AcquireError
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        write!(
            f,
            "requested {} elements, {} remain",
            self.requested, self.remaining
        )
    }
}
impl std::error::Error for AcquireError
{
}
