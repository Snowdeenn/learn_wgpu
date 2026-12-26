use crate::backend::buffer::AllocError;

pub enum GraphError
{
    MultipleProducer,
    CycleDetected,
    Allocation(AllocError),
}
