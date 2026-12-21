use super::InstanceBinding;

pub trait ResolvedInstanceSource<R>
{
    type Gpu: bytemuck::Pod + Send + Sync;

    fn gpu_data(&self, resolved: &R) -> Self::Gpu;

    fn binding() -> InstanceBinding;
}

impl<T, R> ResolvedInstanceSource<R> for &T
where
    T: ResolvedInstanceSource<R> + ?Sized,
{
    type Gpu = T::Gpu;

    fn gpu_data(&self, resolved: &R) -> Self::Gpu
    {
        T::gpu_data(*self, resolved)
    }

    fn binding() -> InstanceBinding
    {
        T::binding()
    }
}
