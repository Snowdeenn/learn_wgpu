//! Storage invariants and row operations.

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
