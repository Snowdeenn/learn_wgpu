//! Tests des queries : ajouter ici un `#[test]` par nouvelle méthode.
//! `sample_storage()` fournit des données communes et un stockage neuf à chaque test.
//! Exécution : `cargo test -p velum --lib query_tests`.

use crate::collections::soa_storage::RawColumnAccess;

use super::{Index, Query, SoaStorage, assert_valid_query};

#[test]
fn raw_mutable_columns_update_disjoint_vectors()
{
    type S = (Vec<f32>, Vec<u32>);
    let mut storage: S = (vec![1.0, 2.0], vec![10, 20]);
    let ptr = &raw mut storage;

    // SAFETY: Both pointers select distinct, live tuple fields. No other access
    // to the storage occurs while the mutable slices are in use.
    unsafe
    {
        let a = <S as RawColumnAccess<0>>::column_mut_ptr(ptr);
        let b = <S as RawColumnAccess<1>>::column_mut_ptr(ptr);
        let a = (&mut *a).as_mut_slice();
        let b = (&mut *b).as_mut_slice();
        a[0] = 42.0;
        b[0] = 100;
    }

    assert_eq!(storage.0, [42.0, 2.0]);
    assert_eq!(storage.1, [100, 20]);
}

#[test]
fn raw_shared_columns_allow_repeated_reads()
{
    type S = (Vec<f32>, Vec<u32>);
    let storage: S = (vec![1.0, 2.0], vec![10, 20]);
    let ptr = &raw const storage;

    // SAFETY: The storage remains alive and all accesses are shared.
    unsafe
    {
        let a = <S as RawColumnAccess<0>>::column_ptr(ptr);
        let b = <S as RawColumnAccess<0>>::column_ptr(ptr);
        assert_eq!((&*a).as_slice(), &[1.0, 2.0]);
        assert_eq!(a, b);
    }
}

#[test]
fn assert_valid_query_accepts_compatible_accesses()
{
    assert_valid_query::<(&mut u32,), (Index<0>,)>();
    assert_valid_query::<(&u32, &u32), (Index<0>, Index<0>)>();
    assert_valid_query::<
        (&u32, &mut String, &u32, &mut bool),
        (Index<0>, Index<1>, Index<0>, Index<2>),
    >();
}

type TestRow = (u32, String, bool);

fn sample_storage() -> SoaStorage<TestRow>
{
    let mut storage = SoaStorage::new();
    storage.push((10, String::from("first"), true));
    storage.push((20, String::from("second"), false));
    storage.push((30, String::from("third"), true));
    storage
}

#[test]
fn fetch_tuple_combines_shared_and_distinct_mutable_columns()
{
    let mut storage = sample_storage();
    let (ids, names, flags) =
        Query::<(&u32, &mut String, &mut bool)>::new().fetch(&mut storage);

    assert_eq!(ids, &[10, 20, 30]);
    names[0].push_str(" updated");
    flags[0] = false;

    assert_eq!(storage.column::<1>()[0], "first updated");
    assert!(!storage.column::<2>()[0]);
}

#[test]
fn fetch_tuple_allows_repeated_shared_access_to_a_column()
{
    let mut storage     = sample_storage();
    let (first, second) = Query::<(&u32, &u32)>::new().fetch(&mut storage);

    assert_eq!(first, &[10, 20, 30]);
    assert_eq!(first.as_ptr(), second.as_ptr());
}

#[test]
fn fetch_single_element_tuple_mutates_its_column()
{
    let mut storage = sample_storage();
    let (ids,)      = Query::<(&mut u32,)>::new().fetch(&mut storage);
    ids[0] = 42;

    assert_eq!(storage.column::<0>(), &[42, 20, 30]);
}

#[test]
fn shared_queries_can_keep_results_alive_together()
{
    let storage                  = sample_storage();
    let ids                      = Query::<&u32>::new().fetch(&storage);
    let (names, flags, same_ids) = Query::<(&String, &bool, &u32)>::new().fetch(&storage);

    assert_eq!(ids, &[10, 20, 30]);
    assert_eq!(names, &["first", "second", "third"]);
    assert_eq!(flags, &[true, false, true]);
    assert_eq!(ids.as_ptr(), same_ids.as_ptr());
    assert_eq!(storage.len(), 3);
}

#[test]
fn shared_tuple_results_outlive_the_query()
{
    let storage = sample_storage();
    let (names, flags) =
    {
        let query = Query::<(&String, &bool)>::new();
        query.fetch(&storage)
    };

    assert_eq!(names.as_ptr(), storage.column::<1>().as_ptr());
    assert_eq!(names[0], "first");
    assert!(flags[0]);
}

#[test]
fn shared_tuple_allows_repeated_reads_in_query_order()
{
    let storage                  = sample_storage();
    let (flags, ids, same_flags) = Query::<(&bool, &u32, &bool)>::new().fetch(&storage);

    assert_eq!(flags, &[true, false, true]);
    assert_eq!(ids, &[10, 20, 30]);
    assert_eq!(flags.as_ptr(), same_flags.as_ptr());
}

#[test]
fn tuples_return_empty_slices_for_empty_storage()
{
    let mut storage  = SoaStorage::<TestRow>::new();
    let (names, ids) = Query::<(&String, &u32)>::new().fetch(&storage);
    assert!(names.is_empty());
    assert!(ids.is_empty());

    let (flags, ids) = Query::<(&mut bool, &mut u32)>::new().fetch(&mut storage);
    assert!(flags.is_empty());
    assert!(ids.is_empty());
}

#[test]
fn explicit_indices_distinguish_columns_with_the_same_type()
{
    let mut storage = SoaStorage::new();
    storage.push((10_u32, 20_u32));
    let (second, first) = Query::<(&mut u32, &mut u32)>::new()
        .fetch::<_, (Index<1>, Index<0>)>(&mut storage);
    second[0] += 2;
    first[0]  += 1;

    let (second, first) = Query::<(&u32, &u32)>::new()
        .fetch::<_, (Index<1>, Index<0>)>(&storage);
    assert_eq!(first, &[11]);
    assert_eq!(second, &[22]);
}

#[test]
fn tuple_query_can_be_reused_after_storage_changes()
{
    let mut storage  = sample_storage();
    let query        = Query::<(&mut String, &u32)>::new();
    let (names, ids) = query.fetch(&mut storage);
    names[0] = ids[0].to_string();
    storage.clear();
    storage.reserve(128);
    storage.push((42, String::from("new"), false));

    let (names, ids) = query.fetch(&mut storage);
    assert_eq!(names, &["new"]);
    assert_eq!(ids, &[42]);
}

#[test]
fn tuple_queries_support_zero_sized_columns()
{
    struct A;
    struct B;
    let mut storage = SoaStorage::new();
    storage.push((A, B));
    storage.push((A, B));

    let (a, b) = Query::<(&A, &B)>::new().fetch(&storage);
    assert_eq!((a.len(), b.len()), (2, 2));
    let (a, b) = Query::<(&mut A, &mut B)>::new().fetch(&mut storage);
    a[0] = A;
    b[1] = B;
    assert_eq!((a.len(), b.len()), (2, 2));
}

macro_rules! test_query_arity {
    ($name:ident; $($column:ident: $ty:ty = $value:expr),+ $(,)?) => {
        #[test]
        fn $name()
        {
            let mut storage = SoaStorage::new();
            storage.push(($($value,)+));

            let ($($column,)+) = Query::<($(&$ty,)+)>::new().fetch(&storage);
            $(assert_eq!($column, &[$value]);)+

            let ($($column,)+) = Query::<($(&mut $ty,)+)>::new().fetch(&mut storage);
            $($column[0] += 1;)+

            let ($($column,)+) = Query::<($(&$ty,)+)>::new().fetch(&storage);
            $(assert_eq!($column, &[$value + 1]);)+
        }
    };
}

test_query_arity!(tuple_arity_1; a: u8 = 1_u8);
test_query_arity!(tuple_arity_2; a: u8 = 1_u8, b: u16 = 2_u16);
test_query_arity!(tuple_arity_3; a: u8 = 1_u8, b: u16 = 2_u16, c: u32 = 3_u32);
test_query_arity!(tuple_arity_4;
    a: u8 = 1_u8, b: u16 = 2_u16, c: u32 = 3_u32, d: u64 = 4_u64);
test_query_arity!(tuple_arity_5;
    a: u8 = 1_u8, b: u16 = 2_u16, c: u32 = 3_u32, d: u64 = 4_u64, e: i8 = 5_i8);
test_query_arity!(tuple_arity_6;
    a: u8 = 1_u8, b: u16 = 2_u16, c: u32 = 3_u32, d: u64 = 4_u64,
    e: i8 = 5_i8, f: i16 = 6_i16);
test_query_arity!(tuple_arity_7;
    a: u8 = 1_u8, b: u16 = 2_u16, c: u32 = 3_u32, d: u64 = 4_u64,
    e: i8 = 5_i8, f: i16 = 6_i16, g: i32 = 7_i32);
test_query_arity!(tuple_arity_8;
    a: u8 = 1_u8, b: u16 = 2_u16, c: u32 = 3_u32, d: u64 = 4_u64,
    e: i8 = 5_i8, f: i16 = 6_i16, g: i32 = 7_i32, h: i64 = 8_i64);
test_query_arity!(tuple_arity_9;
    a: u8 = 1_u8, b: u16 = 2_u16, c: u32 = 3_u32, d: u64 = 4_u64,
    e: i8 = 5_i8, f: i16 = 6_i16, g: i32 = 7_i32, h: i64 = 8_i64, i: usize = 9_usize);
test_query_arity!(tuple_arity_12;
    a: u8 = 1_u8, b: u16 = 2_u16, c: u32 = 3_u32, d: u64 = 4_u64,
    e: i8 = 5_i8, f: i16 = 6_i16, g: i32 = 7_i32, h: i64 = 8_i64,
    i: usize = 9_usize, j: isize = 10_isize, k: u128 = 11_u128, l: i128 = 12_i128);

#[test]
fn fetch_returns_each_column_in_row_order()
{
    let mut storage = sample_storage();

    assert_eq!(Query::<&u32>::new().fetch(&mut storage), &[10, 20, 30]);
    assert_eq!(Query::<&String>::new().fetch(&mut storage), &["first", "second", "third"]);
    assert_eq!(Query::<&bool>::new().fetch(&mut storage), &[true, false, true]);

    assert_eq!(Query::<&u32>::new().fetch(&mut storage), &[10, 20, 30]);
}

#[test]
fn fetch_returns_empty_slices_for_empty_storage()
{
    let mut storage = SoaStorage::<TestRow>::new();

    assert!(Query::<&u32>::new().fetch(&mut storage).is_empty());
    assert!(Query::<&String>::new().fetch(&mut storage).is_empty());
    assert!(Query::<&bool>::new().fetch(&mut storage).is_empty());
}

#[test]
fn fetch_resolves_columns_by_type()
{
    let mut storage = SoaStorage::new();
    storage.push((1_u32, 100_u64));
    storage.push((2_u32, 200_u64));
    let query = Query::<&u32>::new();

    assert_eq!(query.fetch(&mut storage), &[1, 2]);
    assert_eq!(Query::<&u64>::new().fetch(&mut storage), &[100, 200]);
}

#[test]
fn fetch_borrows_values_without_copying_or_cloning()
{
    // Ce type n'implémente ni Copy ni Clone.
    struct Value(u32);
    let mut storage = SoaStorage::new();
    storage.push((Value(42),));

    let original = storage.column::<0>().as_ptr();

    // La tranche reste valide après la destruction de la query.
    let values =
    {
        let query = Query::<&Value>::new();
        query.fetch(&mut storage)
    };

    assert_eq!(values[0].0, 42);
    assert!(std::ptr::eq(values.as_ptr(), original));
}

#[test]
fn query_can_be_reused_after_storage_changes()
{
    let mut storage = sample_storage();
    let query       = Query::<&u32>::new();

    storage.column_mut::<0>()[1] = 99;
    assert_eq!(query.fetch(&mut storage), &[10, 99, 30]);

    storage.swap_remove(0);
    assert_eq!(query.fetch(&mut storage), &[30, 99]);

    storage.pop();
    assert_eq!(query.fetch(&mut storage), &[30]);

    storage.clear();
    assert!(query.fetch(&mut storage).is_empty());

    storage.push((40, String::from("new"), false));
    assert_eq!(query.fetch(&mut storage), &[40]);
}

#[test]
fn fetch_supports_all_nine_column_types()
{
    let mut storage = SoaStorage::new();
    storage.push((1_u8, 2_u16, 3_u32, 4_u64, 5_i8, 6_i16, 7_i32, 8_i64, true));

    assert_eq!(Query::<&u8>::new().fetch(&mut storage), &[1]);
    assert_eq!(Query::<&u16>::new().fetch(&mut storage), &[2]);
    assert_eq!(Query::<&u32>::new().fetch(&mut storage), &[3]);
    assert_eq!(Query::<&u64>::new().fetch(&mut storage), &[4]);
    assert_eq!(Query::<&i8>::new().fetch(&mut storage), &[5]);
    assert_eq!(Query::<&i16>::new().fetch(&mut storage), &[6]);
    assert_eq!(Query::<&i32>::new().fetch(&mut storage), &[7]);
    assert_eq!(Query::<&i64>::new().fetch(&mut storage), &[8]);
    assert_eq!(Query::<&bool>::new().fetch(&mut storage), &[true]);
}

#[test]
fn fetch_mut_updates_each_column_without_changing_other_columns()
{
    let mut storage = sample_storage();

    let numbers: &mut [u32] = Query::<&mut u32>::new().fetch(&mut storage);
    numbers[1] = 99;
    assert_eq!(storage.column::<0>(), &[10, 99, 30]);
    assert_eq!(storage.column::<1>(), &["first", "second", "third"]);
    assert_eq!(storage.column::<2>(), &[true, false, true]);

    let names: &mut [String] = Query::<&mut String>::new().fetch(&mut storage);
    names[0].push_str(" updated");
    let flags: &mut [bool] = Query::<&mut bool>::new().fetch(&mut storage);
    flags[2] = false;

    assert_eq!(storage.column::<0>(), &[10, 99, 30]);
    assert_eq!(storage.column::<1>(), &["first updated", "second", "third"]);
    assert_eq!(storage.column::<2>(), &[true, false, false]);
    assert_eq!(storage.len(), 3);
}

#[test]
fn fetch_mut_returns_empty_slices_for_empty_storage()
{
    let mut storage = SoaStorage::<TestRow>::new();

    assert!(Query::<&mut u32>::new().fetch(&mut storage).is_empty());
    assert!(Query::<&mut String>::new().fetch(&mut storage).is_empty());
    assert!(Query::<&mut bool>::new().fetch(&mut storage).is_empty());
}

#[test]
fn fetch_mut_resolves_columns_by_type()
{
    let mut storage = SoaStorage::new();
    storage.push((1_u32, 100_u64));
    storage.push((2_u32, 200_u64));
    let query = Query::<&mut u32>::new();

    query.fetch(&mut storage)[0]                    = 3;
    Query::<&mut u64>::new().fetch(&mut storage)[1] = 400;

    assert_eq!(storage.column::<0>(), &[3, 2]);
    assert_eq!(storage.column::<1>(), &[100, 400]);
}

#[test]
fn fetch_mut_borrows_values_without_copying_or_cloning()
{
    struct Value(u32);
    let mut storage = SoaStorage::new();
    storage.push((Value(42),));
    let original = storage.column::<0>().as_ptr();

    let values =
    {
        let query = Query::<&mut Value>::new();
        query.fetch(&mut storage)
    };

    assert!(std::ptr::eq(values.as_ptr(), original));
    values[0].0 = 99;
    assert_eq!(storage.column::<0>()[0].0, 99);
}

#[test]
fn mutable_query_can_be_reused_after_storage_changes()
{
    let mut storage = sample_storage();
    let query       = Query::<&mut u32>::new();

    query.fetch(&mut storage)[1] = 99;
    storage.swap_remove(0);
    assert_eq!(query.fetch(&mut storage), &[30, 99]);

    storage.pop();
    assert_eq!(query.fetch(&mut storage), &[30]);

    storage.clear();
    assert!(query.fetch(&mut storage).is_empty());

    storage.push((40, String::from("new"), false));
    query.fetch(&mut storage)[0] += 2;
    assert_eq!(storage.column::<0>(), &[42]);
}

#[test]
fn fetch_mut_supports_all_nine_column_types()
{
    let mut storage = SoaStorage::new();
    storage.push((1_u8, 2_u16, 3_u32, 4_u64, 5_i8, 6_i16, 7_i32, 8_i64, true));

    Query::<&mut u8>::new().fetch(&mut storage)[0]   = 11;
    Query::<&mut u16>::new().fetch(&mut storage)[0]  = 12;
    Query::<&mut u32>::new().fetch(&mut storage)[0]  = 13;
    Query::<&mut u64>::new().fetch(&mut storage)[0]  = 14;
    Query::<&mut i8>::new().fetch(&mut storage)[0]   = 15;
    Query::<&mut i16>::new().fetch(&mut storage)[0]  = 16;
    Query::<&mut i32>::new().fetch(&mut storage)[0]  = 17;
    Query::<&mut i64>::new().fetch(&mut storage)[0]  = 18;
    Query::<&mut bool>::new().fetch(&mut storage)[0] = false;

    assert_eq!(storage.pop(), Some((11, 12, 13, 14, 15, 16, 17, 18, false)));
}

#[test]
fn shared_queries_can_read_successively()
{
    let mut storage = sample_storage();
    let numbers: &[u32] = Query::<&u32>::new().fetch(&mut storage);
    assert_eq!(numbers, &[10, 20, 30]);
    let original = numbers.as_ptr();

    let same_numbers: &[u32] = Query::<&u32>::new().fetch(&mut storage);
    assert!(std::ptr::eq(original, same_numbers.as_ptr()));
    assert_eq!(same_numbers, &[10, 20, 30]);

    let names: &[String] = Query::<&String>::new().fetch(&mut storage);
    assert_eq!(names, &["first", "second", "third"]);
}
