//! Safe query fetching backed by validated raw access.

use super::{Access, AccessMode, Index, RawColumnAccess, Resolve, SoaStorage, Storage, ValidAccess};

pub trait Fetch<Row: Storage, Indices>: Access
{
    fn fetch<'a>(storage: &'a mut SoaStorage<Row>) -> Self::Output<'a>
    where
        Self: 'a;
}

impl<Q, Row, Indices> Fetch<Row, Indices> for Q
where
    Row: Storage,
    Q: RawFetch<Row, Indices>,
    <Q as AccessMode<Indices>>::Mode: ValidAccess,
{
    fn fetch<'a>(storage: &'a mut SoaStorage<Row>) -> Self::Output<'a>
    where
        Self: 'a
    {
        // SAFETY: The exclusive borrow keeps the storage and its columns valid
        // for 'a and prevents other accesses while the result is borrowed.
        // ValidAccess ensures the query's accesses are mutually compatible.
        unsafe
        {
            Q::raw_fetch(&raw mut storage.storage)
        }
    }
}

pub unsafe trait RawFetch<Row: Storage, Indices>: Access + AccessMode<Indices>
{
    /// # Safety

    ///

    /// The storage pointer must be valid for th lifetime 'a.

    /// all accesses must respect the aliasing rules.

    /// The storage and its columns must not be invalidated

    /// while the returned references are alive.

    unsafe fn raw_fetch<'a>(storage: *mut Row::Output) -> Self::Output<'a>
    where
        Self: 'a;
}

unsafe impl<T, Row, const N: usize> RawFetch<Row, Index<N>> for &T
where
    Row: Storage + Resolve<T, N>,
    Row::Output: RawColumnAccess<N, Item = T>,
{
    unsafe fn raw_fetch<'a>(storage: *mut <Row as Storage>::Output) -> Self::Output<'a>
    where
        Self: 'a
    {
        // SAFETY: Guaranteed by the caller.
        let ptr = unsafe
        {
            <Row::Output as RawColumnAccess<N>>::column_ptr(storage)
        };

        // SAFETY: The caller guarantees validity and shared access.
        unsafe
        {
            (&*ptr).as_slice()
        }
    }
}

unsafe impl<T, Row, const N: usize> RawFetch<Row, Index<N>> for &mut T
where
    Row: Storage + Resolve<T, N>,
    Row::Output: RawColumnAccess<N, Item = T>,
{
    unsafe fn raw_fetch<'a>(storage: *mut <Row as Storage>::Output) -> Self::Output<'a>
    where
        Self: 'a
    {
        // SAFETY: Guaranteed by the caller.
        let ptr = unsafe
        {
            <Row::Output as RawColumnAccess<N>>::column_ptr(storage)
        };

        // SAFETY: The caller guarantees validity and shared access.
        unsafe
        {
            (&mut *ptr).as_mut_slice()
        }
    }
}

macro_rules! impl_raw_fetch {
    ($($ty:ident: $idx:ident $(,)?)+) => {
       unsafe impl<Row, $($ty, $idx,)+> RawFetch<Row, ($($idx,)+)> for ($($ty,)+)
        where
            Row: Storage,
            $($ty: RawFetch<Row, $idx>,)+
            <($($ty,)+) as AccessMode<($($idx,)+)>>::Mode: ValidAccess,
        {
            unsafe fn raw_fetch<'a>(storage: *mut Row::Output) -> Self::Output<'a>
            where
                Self: 'a,
            {
                // SAFETY:
                // The caller guarantees storage validity.
                // ValidAccess guarantees internal compatibility.
                unsafe { ($($ty::raw_fetch(storage),)+)}
            }
        }
    };
}

impl_raw_fetch!(A: IA);
impl_raw_fetch!(A: IA, B: IB);
impl_raw_fetch!(A: IA, B: IB, C: IC);
impl_raw_fetch!(A: IA, B: IB, C: IC, D: ID);
impl_raw_fetch!(A: IA, B: IB, C: IC, D: ID, E: IE);
impl_raw_fetch!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF);
impl_raw_fetch!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF, G: IG);
impl_raw_fetch!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF, G: IG, H: IH);
impl_raw_fetch!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF, G: IG, H: IH, I: II);
