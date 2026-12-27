use velum::{memory::*, validation::Const, ScratchBuffer};
fn main()
{
    let mut b = ScratchBuffer::<u8, Elements<Const<2>>>::new();
    let mut s = b.begin::<Requirement<Elements<Const<2>>>>();
    let _     = s.linear::<Const<2>>().push_block([1, 2, 3]);
}
