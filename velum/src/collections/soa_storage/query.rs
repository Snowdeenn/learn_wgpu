//! Typed query entry point.

use std::marker::PhantomData;

use super::{Access, Fetch, SoaStorage, Storage};

pub struct Query<Q>
{
    _marker: PhantomData<Q>
}

impl<Q> Query<Q>
{
    pub fn new() -> Self
    {
        Self
        {
            _marker: PhantomData
        }
    }
}

impl<Q: Access> Query<Q>
{
    pub fn fetch<'a, Row, Indices>(&self, storage: &'a mut SoaStorage<Row>) -> Q::Output<'a>
    where
        Row: Storage,
        Q: Fetch<Row, Indices> + 'a,
    {
        Q::fetch(storage)
    }
}
