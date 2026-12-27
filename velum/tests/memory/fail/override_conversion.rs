#[path = "../support.rs"]
mod collections;
use collections::validation;

use collections::memory::*;
use collections::validation::Const;

struct Local;

impl ToElementsExact<Local> for Bytes<Const<4>>
{
    type Output = Elements<Const<99>>;

    fn to_elements_exact() -> Self::Output
    {
        Elements::<Const<99>>::new()
    }
}

fn main()
{
}
