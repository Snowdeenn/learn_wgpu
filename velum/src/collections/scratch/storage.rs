//! Initial Vec backend: natural T alignment and no initialized elements.
use std::collections::TryReserveError;
pub(super) struct VecStorage<T>(Vec<T>);
impl<T> VecStorage<T> {
    pub(super) fn try_new(capacity: usize) -> Result<Self, TryReserveError> {
        let mut values = Vec::new();
        values.try_reserve_exact(capacity)?;
        Ok(Self(values))
    }
    pub(super) fn capacity(&self) -> usize { self.0.capacity() }
    pub(super) fn len(&self) -> usize { self.0.len() }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reserve_error_is_returned() { assert!(VecStorage::<u8>::try_new(usize::MAX).is_err()); }
}
