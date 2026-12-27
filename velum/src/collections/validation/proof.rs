use core::marker::PhantomData;

use super::logic::Proposition;

pub struct Proof<P: Proposition>
{
    marker: PhantomData<P>,
}

impl<P: Proposition> Proof<P>
{
    pub const fn verify() -> Self
    {
        const
        {
            assert!(P::VALUE, "Static proposition is false")
        }

        Self
        {
            marker: PhantomData,
        }
    }
}
