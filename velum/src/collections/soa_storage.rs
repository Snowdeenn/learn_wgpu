//! Structure-of-arrays storage and typed column queries.

mod access;
mod columns;
mod fetch;
mod query;
mod row;
mod validation;

// Preserve the entry points of this module, including those not yet used by the crate.
#[allow(unused_imports)]
pub use {
    access::{Access, AccessMode, AccessModes},
    columns::{Columns, ColumnsAcess, RawColumnAccess},
    fetch::{Fetch, RawFetch},
    query::Query,
    row::{Resolve, Storage},
    validation::{Compatible, CompatibleTuple, Distinct, Index, Read, ValidAccess, Write},
};

mod sealed
{
    pub trait Storage
    {
    }
    pub trait Columns
    {
    }
    pub trait Distinct<Rhs>
    {
    }
    pub trait Compatible<Rhs>
    {
    }
    pub trait ValidAccess
    {
    }
    pub trait AccessMode<I>
    {
    }
}

pub struct SoaStorage<Row: Storage>
{
    storage: Row::Output,
}

impl<Row: Storage> SoaStorage<Row>
{
    pub fn new() -> Self
    {
        Self
        {
            storage: Row::storage()
        }
    }
    pub fn with_capacity(count: usize) -> Self
    {
        Self
        {
            storage: Row::storage_with_capacity(count)
        }
    }
    fn mutate<R>(&mut self, f: impl FnOnce(&mut Row::Output) -> R,) -> R
    {
        debug_assert!(self.storage.is_valid());

        let result = f(&mut self.storage);

        debug_assert!(self.storage.is_valid());

        result
    }
    pub fn column<const INDEX: usize>(&self) -> &[<Row::Output as ColumnsAcess<INDEX>>::Item] 
    where 
        Row::Output: ColumnsAcess<INDEX>,
    {
        self.storage.column()
    }
    pub fn column_mut<const INDEX: usize>(&mut self) -> &mut [<Row::Output as ColumnsAcess<INDEX>>::Item]
    where 
        Row::Output: ColumnsAcess<INDEX>,
    {
        self.storage.column_mut()
    }
    pub fn push(&mut self, row: Row)
    {
        self.mutate(|storage| storage.push(row));
    }
    pub fn len(&self) -> usize
    {
        self.storage.len()
    }
    pub fn pop(&mut self) -> Option<Row>
    {
        self.mutate(|storage| storage.pop())
    }
    pub fn clear(&mut self)
    {
        self.mutate(|storage| storage.clear())
    }
    pub fn swap_remove(&mut self, idx: usize) -> Row
    {
        self.mutate(|storage| storage.swap_remove(idx))
    }
    pub fn reserve(&mut self, add: usize)
    {
        self.mutate(|storage| storage.reserve(add))
    }
    pub fn is_empty(&self) -> bool
    {
        self.storage.is_empty()
    }
}

impl<Row: Storage> Default for SoaStorage<Row>
{
    fn default() -> Self
    {
        Self::new()
    }
}

#[cfg(test)]
fn assert_valid_query<Q, Indices>()
where
    Q: AccessModes<Indices>,
    Q::Modes: ValidAccess,
{
}

#[cfg(test)]
mod query_tests;

#[cfg(test)]
mod compile_tests;

#[cfg(test)]
mod tests;
