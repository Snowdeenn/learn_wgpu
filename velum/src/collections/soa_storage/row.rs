//! Row layout and column index resolution.

use super::{Columns, sealed};

pub trait Storage: Sized + sealed::Storage
{
    type Output: Columns<Row = Self>;

    fn storage() -> Self::Output;
    fn storage_with_capacity(count: usize) -> Self::Output;
}

macro_rules! impl_storage {
    ($($ty:ident,)*) => {
       impl<$($ty),*> sealed::Storage for ($($ty,)*) {}

       impl<$($ty),*> Storage for ($($ty,)*) {
           type Output = ($(Vec<$ty>,)*);

           fn storage() -> Self::Output {
                ($(Vec::<$ty>::new(),)*)
           }
           fn storage_with_capacity(count: usize) -> Self::Output {
            ($(Vec::<$ty>::with_capacity(count),)*)
           }
       }
    };
}

impl_storage!(A,);
impl_storage!(A, B,);
impl_storage!(A, B, C,);
impl_storage!(A, B, C, D,);
impl_storage!(A, B, C, D, E,);
impl_storage!(A, B, C, D, E, F,);
impl_storage!(A, B, C, D, E, F, G,);
impl_storage!(A, B, C, D, E, F, G, H,);
impl_storage!(A, B, C, D, E, F, G, H, I,);
impl_storage!(A, B, C, D, E, F, G, H, I, J,);
impl_storage!(A, B, C, D, E, F, G, H, I, J, K,);
impl_storage!(A, B, C, D, E, F, G, H, I, J, K, L,);

pub trait Resolve<T, const INDEX: usize>
{
}

macro_rules! impl_resolve {
    ($($ty:ident: $idx:literal),+ $(,)?) => {
        impl_resolve!(@each ($($ty),+); $($ty: $idx,)+);
    };

    (@each ($($row:ident),+); $ty:ident: $idx:literal, $($rest:tt)*) => {
        impl<$($row),+> Resolve<$ty, $idx> for ($($row,)+) {}

        impl_resolve!(@each ($($row),+); $($rest)*);
    };

    (@each ($($row:ident),+);) => {};
}

impl_resolve!(A: 0);
impl_resolve!(A: 0, B: 1);
impl_resolve!(A: 0, B: 1, C: 2);
impl_resolve!(A: 0, B: 1, C: 2, D: 3);
impl_resolve!(A: 0, B: 1, C: 2, D: 3, E: 4);
impl_resolve!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5);
impl_resolve!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6);
impl_resolve!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7);
impl_resolve!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8);
impl_resolve!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9);
impl_resolve!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10);
impl_resolve!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10, L: 11);
