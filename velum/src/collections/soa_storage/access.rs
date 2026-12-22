//! Query output types and access modes.


use super::{Read, Write, sealed};

pub trait ReadOnly
{
}

impl<T> ReadOnly for &T
{
}

macro_rules! impl_read_only {
    ($($ty:ident,)+) => {
       impl<$($ty: ReadOnly,)+> ReadOnly for ($($ty,)+) {}
    };
}

impl_read_only!(A,);
impl_read_only!(A, B,);
impl_read_only!(A, B, C,);
impl_read_only!(A, B, C, D,);
impl_read_only!(A, B, C, D, E,);
impl_read_only!(A, B, C, D, E, F,);
impl_read_only!(A, B, C, D, E, F, G,);
impl_read_only!(A, B, C, D, E, F, G, H,);
impl_read_only!(A, B, C, D, E, F, G, H, I,);
impl_read_only!(A, B, C, D, E, F, G, H, I, J,);
impl_read_only!(A, B, C, D, E, F, G, H, I, J, K,);
impl_read_only!(A, B, C, D, E, F, G, H, I, J, K, L,);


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
impl_access!(A, B, C, D, E, F, G, H, I, J);
impl_access!(A, B, C, D, E, F, G, H, I, J, K);
impl_access!(A, B, C, D, E, F, G, H, I, J, K, L);

pub trait AccessMode<I>: sealed::AccessMode<I>
{
    type Mode;
}

impl<T, I> sealed::AccessMode<I> for &T
{
}
impl<T, I> sealed::AccessMode<I> for &mut T
{
}

impl<T, I> AccessMode<I> for &T
{
    type Mode = Read<I>;
}
impl<T, I> AccessMode<I> for &mut T
{
    type Mode = Write<I>;
}

/// Transforme un tuple d'accès en tuple de modes, dans le même ordre.
pub trait AccessModes<Indices>
{
    type Modes;
}

macro_rules! impl_access_modes {
    ($($access:ident: $index:ident),+ $(,)?) => {
        impl<$($access, $index),+> sealed::AccessMode<($($index,)+)>
            for ($($access,)+)
        where
            $($access: AccessMode<$index>,)+
        {}

        impl<$($access, $index),+> AccessMode<($($index,)+)> for ($($access,)+)
        where
            $($access: AccessMode<$index>,)+
        {
            type Mode = ($(<$access as AccessMode<$index>>::Mode,)+);
        }

        impl<$($access, $index),+> AccessModes<($($index,)+)> for ($($access,)+)
        where
            $($access: AccessMode<$index>,)+
        {
            type Modes = ($(<$access as AccessMode<$index>>::Mode,)+);
        }
    };
}

impl_access_modes!(A: IA);
impl_access_modes!(A: IA, B: IB);
impl_access_modes!(A: IA, B: IB, C: IC);
impl_access_modes!(A: IA, B: IB, C: IC, D: ID);
impl_access_modes!(A: IA, B: IB, C: IC, D: ID, E: IE);
impl_access_modes!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF);
impl_access_modes!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF, G: IG);
impl_access_modes!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF, G: IG, H: IH);
impl_access_modes!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF, G: IG, H: IH, I: II);
impl_access_modes!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF, G: IG, H: IH, I: II, J: IJ);
impl_access_modes!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF, G: IG, H: IH, I: II, J: IJ, K: IK);
impl_access_modes!(A: IA, B: IB, C: IC, D: ID, E: IE, F: IF, G: IG, H: IH, I: II, J: IJ, K: IK, L: IL);
