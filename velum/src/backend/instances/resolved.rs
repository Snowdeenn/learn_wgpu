use super::{InstanceSource, ResolvedInstanceSource, InstanceBinding};

pub struct Resolved<T, R>
{
    source:   T,
    resolved: R,
}

impl<T, R> Resolved<T, R>
{
    pub fn new(source: T, resolved: R) -> Self
    {
        Self
        {
            source,
            resolved
        }
    }

    pub fn source(&self) -> &T
    {
        &self.source
    }

    pub fn resolved(&self) -> &R
    {
        &self.resolved
    }

    pub fn into_parts(self) -> (T, R)
    {
        (self.source, self.resolved)
    }
}

impl<T, R> InstanceSource for Resolved<T, R>
where
    T: ResolvedInstanceSource<R>,
{
    type Gpu = T::Gpu;

    fn gpu_data(&self) -> Self::Gpu
    {
        self.source.gpu_data(&self.resolved)
    }

    fn binding() -> InstanceBinding
    {
        T::binding()
    }
}

pub fn resolve<T, R, E>(source: T, resolver: impl FnOnce(&T) -> Result<R, E>) -> Result<Resolved<T, R>, E>
{
    let resolved = resolver(&source)?;

    Ok(Resolved::new(source, resolved))
}
