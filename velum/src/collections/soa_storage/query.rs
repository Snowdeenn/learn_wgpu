//! Typed query entry point.

use std::{marker::PhantomData};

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
    pub fn fetch<'a, Borrow, Indices>(&self, storage: Borrow) -> Q::Output<'a>
    where
        Q: Fetch<'a, Borrow, Indices> + 'a,
    {
        Q::fetch(storage)
    }
}
