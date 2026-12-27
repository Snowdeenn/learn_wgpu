#[path = "../support.rs"]
mod collections;
use collections::validation;

use core::{marker::PhantomData, mem};

use collections::memory::*;
use collections::validation::{Add, Const, Mul};

fn encode<Q: ToBytes<T>, T>() -> Q::Output
{
    Q::to_bytes()
}

fn decode<Q: ToElementsExact<T>, T>() -> Q::Output
{
    Q::to_elements_exact()
}

fn main()
{
    type Count = Add<Const<1000>, Const<24>>;
    type Output = <Elements<Count> as ToBytes<u32>>::Output;
    let _: PhantomData<Bytes<Mul<Count, SizeOf<u32>>>> = PhantomData::<Output>;
    const VALUE: usize  = Output::VALUE;
    const BYTES: Output = Output::new();
    assert_eq!(VALUE, 4096);
    assert_eq!(mem::size_of_val(&BYTES), 0);
    let _: Output = encode::<Elements<Count>, u32>();
    let _ = decode::<Output, u32>();
    let _ = <Bytes<Const<0>> as ToElementsExact<u32>>::to_elements_exact();
    let _ = <Elements<Const<
    {
        usize::MAX
    }>> as ToBytes<()>>::to_bytes();
    let _ = <Bytes<Const<
    {
        usize::MAX
    }>> as ToElementsCeil<u16>>::to_elements_ceil();
    let _ = Alignment::<AlignOf<u32>>::new();
    let _ = ByteOffset::<Const<0>>::new();
    let _ = ElementOffset::<Const<0>>::new();
}
