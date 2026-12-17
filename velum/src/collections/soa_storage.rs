use std::any::{TypeId, Any};
use std::collections::{HashMap, HashSet};

use crate::collections::dense_arena::DenseArena;

pub struct SoaStorage1
{
    len:      usize,
    types:    HashSet<TypeId>,
    storages: HashMap<TypeId, Vec<Box<dyn Any>>>,
}

pub struct SoaStorage2
{
    // len commune a tout les storages ? pour éviter lors des itérations des index out of range
    len:      usize,
    types:    HashSet<TypeId>,
    strogaes: HashMap<TypeId, DenseArena<Box<dyn Any>>>,
}
