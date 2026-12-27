#![allow(unused_imports)]
use velum::collections::scratch::*;
use velum::{memory::*, validation::Const, ScratchBuffer};
type C = Elements<Const<8>>;
type P = Requirement<C>;
fn main()
{
    use std::rc::Rc;
    let mut b = ScratchBuffer::<Rc<u8>, C>::new();
    let mut s = b.begin::<P>();
    let mut v = s.exact::<Const<1>>().fill_with(|_| Rc::new(1));
    std::thread::scope(|scope|
        {
            let slice = v.as_mut_slice();
            scope.spawn(move ||
                {
                    slice[0] = Rc::new(2);
                });
        });
}
