use velum::{memory::*, validation::Const, ScratchBuffer};
fn main()
{
    let mut b     = ScratchBuffer::<u8, Elements<Const<2>>>::new();
    let mut s     = b.begin::<Requirement<Elements<Const<2>>>>();
    let view      = s.exact::<Const<1>>().from_array([1]);
    let _finished = s.finish();
    println!("{:?}", view.as_slice());
}
