//! Column storage, safe access and raw pointer projection.

use super::sealed;

pub trait Columns: sealed::Columns
{
    type Row;

    fn is_valid(&self) -> bool;

    fn assert_valid(&self)
    {
        assert!(
            self.is_valid(),
            "Columns length invariant violated"
        );
    }

    fn len(&self) -> usize;

    fn push(&mut self, row: Self::Row);

    fn pop(&mut self) -> Option<Self::Row>;

    fn swap_remove(&mut self, index: usize) -> Self::Row;

    fn reserve(&mut self, additional: usize);

    fn clear(&mut self);

    fn is_empty(&self) -> bool
    {
        self.len() == 0
    }
}

macro_rules! impl_columns {
    ($($ty:ident: $idx:tt,)*) => {
       impl<$($ty),*> sealed::Columns for ($(Vec<$ty>,)*) {}

       impl<$($ty),*> Columns for ($(Vec<$ty>,)*) {
           type Row = ($($ty,)*);

            fn is_valid(&self) -> bool {
                $(self.$idx.len() == self.0.len())&&+
            }

            fn len(&self) -> usize {
                self.0.len()
            }

            fn push(&mut self, row: Self::Row) {
                self.reserve(1);
                $(self.$idx.push(row.$idx);)+
            }

            fn pop(&mut self) -> Option<Self::Row> {
                if self.len() == 0 {
                    return None;
                }
                let row = ($(self.$idx.pop().unwrap(),)+);

                Some(row)
            }

            fn swap_remove(&mut self, index: usize) -> Self::Row {
                let row = ($(self.$idx.swap_remove(index),)+);

                row
            }

            fn reserve(&mut self, additional: usize) {
                $(self.$idx.reserve(additional);)*
            }

            fn clear(&mut self) {
                $(self.$idx.clear();)*
            }
       }
    };
}

impl_columns!(A: 0,);
impl_columns!(A: 0, B: 1,);
impl_columns!(A: 0, B: 1, C: 2,);
impl_columns!(A: 0, B: 1, C: 2, D: 3,);
impl_columns!(A: 0, B: 1, C: 2, D: 3, E: 4,);
impl_columns!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5,);
impl_columns!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6,);
impl_columns!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7,);
impl_columns!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8,);
impl_columns!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9,);
impl_columns!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10,);
impl_columns!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10, L: 11,);

pub trait ColumnsAcess<const INDEX: usize>
{
    type Item;

    fn column(&self) -> &[Self::Item];
    fn column_mut(&mut self) -> &mut [Self::Item];
}

macro_rules! impl_columns_access {
    ($($ty:ident: $idx:tt,)+) => {
       impl_columns_access!{@generate ($($ty),+); $($ty: $idx,)+}
    };

    (@generate ($($all:ident),+); $ty:ident: $idx:tt, $($rest:tt)*) => {
        impl<$($all),+> ColumnsAcess<$idx> for ($(Vec<$all>,)+) {
            type Item = $ty;

            fn column(&self) -> &[Self::Item] {
                self.$idx.as_slice()
            }

            fn column_mut(&mut self) -> &mut [Self::Item] {
                self.$idx.as_mut_slice()
            }
        }

        impl_columns_access!(@generate ($($all),+); $($rest)*);
    };

    (@generate ($($all:ident),+);) => {};
}

impl_columns_access!(A: 0,);
impl_columns_access!(A: 0, B: 1,);
impl_columns_access!(A: 0, B: 1, C: 2,);
impl_columns_access!(A: 0, B: 1, C: 2, D: 3,);
impl_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4,);
impl_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5,);
impl_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6,);
impl_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7,);
impl_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8,);
impl_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9,);
impl_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10,);
impl_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10, L: 11,);

/// Raw access to the vector backing a column.
///
/// # Safety
///
/// Implementations must return a pointer to the column selected by `INDEX`,
/// consistent with `ColumnsAcess<INDEX>`. Distinct indices must refer to
/// disjoint vectors within the storage.
pub unsafe trait RawColumnAccess<const INDEX: usize>: ColumnsAcess<INDEX>
{
    /// # Safety

    ///

    /// `storage` must point to a live, properly aligned

    /// and initialized storage value.

    unsafe fn column_mut_ptr(storage: *mut Self) -> *mut Vec<Self::Item>;
    unsafe fn column_ptr(storage: *const Self) -> *const Vec<Self::Item>;
}

macro_rules! impl_raw_columns_access {
    ($($ty:ident: $idx:tt,)+) => {
        impl_raw_columns_access!(@generate ($($ty),+); $($ty: $idx,)+);
    };
    (@generate ($($all:ident),+); $ty:ident: $idx:tt, $($rest:tt)*) => {
        // SAFETY: Each index projects directly to its corresponding tuple field.
        // Different fields are disjoint, and ColumnsAcess uses the same field.
        unsafe impl<$($all),+> RawColumnAccess<$idx> for ($(Vec<$all>,)+) {
            unsafe fn column_mut_ptr(storage: *mut Self) -> *mut Vec<Self::Item> {
                unsafe { &raw mut (*storage).$idx }
            }
            unsafe fn column_ptr(storage: *const Self) -> *const Vec<Self::Item> {
                unsafe { &raw const (*storage).$idx }
            }
        }
        impl_raw_columns_access!(@generate ($($all),+); $($rest)*);
    };
    (@generate ($($all:ident),+);) => {};

}

impl_raw_columns_access!(A: 0,);
impl_raw_columns_access!(A: 0, B: 1,);
impl_raw_columns_access!(A: 0, B: 1, C: 2,);
impl_raw_columns_access!(A: 0, B: 1, C: 2, D: 3,);
impl_raw_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4,);
impl_raw_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5,);
impl_raw_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6,);
impl_raw_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7,);
impl_raw_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8,);
impl_raw_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9,);
impl_raw_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10,);
impl_raw_columns_access!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10, L: 11,);
