use std::marker::PhantomData;

mod sealed
{
    pub trait Storage
    {
    }
    pub trait Columns
    {
    }
}

pub trait Storage: Sized + sealed::Storage
{
    type Output: Columns<Row = Self>;

    fn storage() -> Self::Output;
}

macro_rules! impl_storage {
    ($($ty:ident,)*) => {
       impl<$($ty),*> sealed::Storage for ($($ty,)*) {}

       impl<$($ty),*> Storage for ($($ty,)*) {
           type Output = ($(Vec<$ty>,)*);

           fn storage() -> Self::Output {
                ($(Vec::<$ty>::new(),)*)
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

impl<Q: Access> Query<Q> {
    pub fn fetch<'a, Row, const INDEX: usize>(&self, storage: &'a mut SoaStorage<Row>) -> Q::Output<'a>
    where
        Row: Storage,
        Q: Fetch<Row, INDEX> + 'a,
    {
        Q::fetch(storage)
    }
}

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

pub trait Access
{
    type Output<'a>
    where 
        Self: 'a;
}

impl<T> Access for &T
{
    type Output<'a> = &'a [T] where Self: 'a;
}

impl<T> Access for &mut T
{
    type Output<'a> = &'a mut [T] where Self: 'a;
}

macro_rules! impl_access {
    ($($ty:ident),+ $(,)?) => {
        impl<$($ty: Access),+> Access for ($($ty,)+) {
            type Output<'a> = ($($ty::Output<'a>,)+) where Self: 'a;
        }
    };
}

impl_access!(A);
impl_access!(A, B);
impl_access!(A, B, C);
impl_access!(A, B, C, D);
impl_access!(A, B, C, D, E);
impl_access!(A, B, C, D, E, F);
impl_access!(A, B, C, D, E, F, G);
impl_access!(A, B, C, D, E, F, G, H);
impl_access!(A, B, C, D, E, F, G, H, I);

pub trait Fetch<Row: Storage, const INDEX: usize>: Access
{
    fn fetch<'a>(storage: &'a mut SoaStorage<Row>) -> Self::Output<'a> 
    where
        Self: 'a;
}

impl<T, Row, const INDEX: usize> Fetch<Row, INDEX> for &T
where
    Row: Storage + Resolve<T, INDEX>,
    Row::Output: ColumnsAcess<INDEX, Item = T>
{
    fn fetch<'a>(storage: &'a mut SoaStorage<Row>) -> Self::Output<'a> 
    where
        Self: 'a
    {
        storage.column::<INDEX>()
    }
}

impl<T, Row, const INDEX: usize> Fetch<Row, INDEX> for &mut T
where
    Row: Storage + Resolve<T, INDEX>,
    Row::Output: ColumnsAcess<INDEX, Item = T>
{
    fn fetch<'a>(storage: &'a mut SoaStorage<Row>) -> Self::Output<'a> 
    where
        Self: 'a
    {
        storage.column_mut::<INDEX>()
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
mod query_tests;

#[cfg(test)]
mod tests
{
    use super::{Columns, SoaStorage, Storage};
    use std::{cell::Cell, rc::Rc};

    macro_rules! test_tuple_arity {
        ($name:ident, $($value:expr),+ $(,)?) => {
            #[test]
            fn $name()
            {
                let mut storage = SoaStorage::new();
                let row = ($($value,)+);
                assert!(storage.is_empty());
                storage.push(row);
                storage.push(row);
                assert_eq!(storage.len(), 2);
                storage.storage.assert_valid();
                assert_eq!(storage.swap_remove(0), row);
                assert_eq!(storage.len(), 1);
                assert_eq!(storage.pop(), Some(row));
                assert_eq!(storage.pop(), None);
                assert!(storage.is_empty());
                storage.storage.assert_valid();
            }
        };
    }

    test_tuple_arity!(one_column, 1_u8)
    ;
    test_tuple_arity!(two_columns, 1_u8, 2_u16)
    ;
    test_tuple_arity!(three_columns, 1_u8, 2_u16, 3_u32)
    ;
    test_tuple_arity!(four_columns, 1_u8, 2_u16, 3_u32, 4_u64)
    ;
    test_tuple_arity!(five_columns, 1_u8, 2_u16, 3_u32, 4_u64, 5_i8)
    ;
    test_tuple_arity!(six_columns, 1_u8, 2_u16, 3_u32, 4_u64, 5_i8, 6_i16)
    ;
    test_tuple_arity!(seven_columns, 1_u8, 2_u16, 3_u32, 4_u64, 5_i8, 6_i16, 7_i32)
    ;
    test_tuple_arity!(eight_columns, 1_u8, 2_u16, 3_u32, 4_u64, 5_i8, 6_i16, 7_i32, 8_i64)
    ;
    test_tuple_arity!(nine_columns, 1_u8, 2_u16, 3_u32, 4_u64, 5_i8, 6_i16, 7_i32, 8_i64, true)
    ;

    #[test]
    fn new_and_default_are_empty()
    {
        for mut storage in [SoaStorage::<(u32, String)>::new(), SoaStorage::default()]
        {
            assert_eq!(storage.len(), 0);
            assert!(storage.is_empty());
            assert!(storage.storage.is_valid());
            assert_eq!(storage.pop(), None);
            storage.clear();
            assert!(storage.is_empty());
        }
    }

    #[test]
    fn push_splits_rows_into_columns_and_pop_returns_them_in_reverse_order()
    {
        let mut storage = SoaStorage::new();
        storage.push((1, String::from("first"), vec![10]));
        storage.push((2, String::from("second"), vec![20, 30]));

        assert_eq!(storage.len(), 2);
        assert!(!storage.is_empty());
        assert_eq!(storage.storage.0, vec![1, 2]);
        assert_eq!(storage.storage.1, vec!["first", "second"]);
        assert_eq!(storage.storage.2, vec![vec![10], vec![20, 30]]);
        assert_eq!(storage.pop(), Some((2, String::from("second"), vec![20, 30])));
        assert_eq!(storage.pop(), Some((1, String::from("first"), vec![10])));
        assert_eq!(storage.pop(), None);
        storage.storage.assert_valid();
    }

    #[test]
    fn swap_remove_moves_the_last_row_into_the_removed_slot()
    {
        for index in 0..4
        {
            let mut storage  = SoaStorage::new();
            let mut expected = Vec::new();
            for id in 0..4
            {
                let row = (id, format!("row {id}"));
                storage.push(row.clone());
                expected.push(row);
            }

            assert_eq!(storage.swap_remove(index), expected.swap_remove(index));
            assert_eq!(storage.len(), expected.len());
            storage.storage.assert_valid();
            while let Some(row) = expected.pop()
            {
                assert_eq!(storage.pop(), Some(row));
            }
            assert!(storage.is_empty());
        }
    }

    #[test]
    #[should_panic(expected = "swap_remove index")]
    fn swap_remove_panics_on_empty_storage()
    {
        SoaStorage::<(u32, String)>::new().swap_remove(0);
    }

    #[test]
    #[should_panic(expected = "swap_remove index")]
    fn swap_remove_panics_at_length()
    {
        let mut storage = SoaStorage::new();
        storage.push((1, String::from("first")));
        storage.swap_remove(storage.len());
    }

    #[test]
    fn reserve_grows_every_column_without_changing_rows()
    {
        let mut storage = SoaStorage::<(u32, String, Vec<u8>)>::new();
        storage.reserve(8);
        assert!(storage.is_empty());
        assert!(storage.storage.0.capacity() >= 8);
        assert!(storage.storage.1.capacity() >= 8);
        assert!(storage.storage.2.capacity() >= 8);

        storage.push((42, String::from("kept"), vec![1, 2]));
        storage.reserve(32);
        storage.reserve(0);
        assert_eq!(storage.len(), 1);
        assert!(storage.storage.0.capacity() >= 33);
        assert!(storage.storage.1.capacity() >= 33);
        assert!(storage.storage.2.capacity() >= 33);
        storage.storage.assert_valid();
        assert_eq!(storage.pop(), Some((42, String::from("kept"), vec![1, 2])));
    }

    #[test]
    fn clear_keeps_capacity_and_allows_reuse()
    {
        let mut storage = SoaStorage::new();
        storage.push((1, String::from("old")));
        storage.push((2, String::from("other")));
        let capacities = (storage.storage.0.capacity(), storage.storage.1.capacity());

        storage.clear();
        assert_eq!(storage.len(), 0);
        assert!(storage.is_empty());
        assert!(storage.storage.0.is_empty());
        assert!(storage.storage.1.is_empty());
        assert_eq!((storage.storage.0.capacity(), storage.storage.1.capacity()), capacities);
        assert_eq!(storage.pop(), None);

        storage.push((3, String::from("new")));
        assert_eq!(storage.pop(), Some((3, String::from("new"))));
        storage.storage.assert_valid();
    }

    #[test]
    fn columns_detect_mismatched_lengths()
    {
        let mut columns = <(u32, String, bool)>::storage();
        columns.assert_valid();
        columns.0.push(1);
        assert!(!columns.is_valid());
        columns.1.push(String::from("first"));
        assert!(!columns.is_valid());
        columns.2.push(true);
        columns.assert_valid();
        columns.2.push(false);
        assert!(!columns.is_valid());
    }

    #[test]
    #[should_panic(expected = "Columns length invariant violated")]
    fn assert_valid_panics_for_mismatched_columns()
    {
        (vec![1], Vec::<String>::new()).assert_valid();
    }

    #[test]
    fn mixed_operations_match_a_vector_of_rows()
    {
        let mut storage  = SoaStorage::new();
        let mut expected = Vec::new();
        for step in 0..256
        {
            match step % 8
            {
                0..=3 =>
                {
                    let row = (step, format!("row {step}"), vec![step; step % 5]);
                    storage.push(row.clone());
                    expected.push(row);
                }
                4 =>
                {
                    let index = expected.len() / 2;
                    assert_eq!(storage.swap_remove(index), expected.swap_remove(index));
                }
                5 => assert_eq!(storage.pop(), expected.pop()),
                6 => storage.reserve(step),
                _ =>
                {
                    storage.clear();
                    expected.clear();
                }
            }
            assert_eq!(storage.len(), expected.len());
            assert_eq!(storage.is_empty(), expected.is_empty());
            storage.storage.assert_valid();
            let actual: Vec<_> = storage
                .storage
                .0
                .iter()
                .copied()
                .zip(storage.storage.1.iter().cloned())
                .zip(storage.storage.2.iter().cloned())
                .map(|((id, name), values)| (id, name, values))
                .collect();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn owned_values_are_dropped_exactly_once()
    {
        struct DropCounter(Rc<Cell<usize>>);
        impl Drop for DropCounter
        {
            fn drop(&mut self)
            {
                self.0.set(self.0.get() + 1);
            }
        }

        let drops = Rc::new(Cell::new(0));
        let row   = || (DropCounter(Rc::clone(&drops)), DropCounter(Rc::clone(&drops)));
        {
            let mut storage = SoaStorage::new();
            storage.push(row());
            storage.push(row());
            storage.push(row());
            let popped  = storage.pop().unwrap();
            let removed = storage.swap_remove(0);
            assert_eq!(drops.get(), 0);
            storage.clear();
            assert_eq!(drops.get(), 2);
            drop(popped);
            assert_eq!(drops.get(), 4);
            drop(removed);
            assert_eq!(drops.get(), 6);
            storage.push(row());
        }
        assert_eq!(drops.get(), 8);
    }
}
