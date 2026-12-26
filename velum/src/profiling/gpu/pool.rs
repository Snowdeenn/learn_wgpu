use super::{GpuProfilingConfig, QueryBlockId, TimestampPair, next_block};
use std::sync::{Arc, Mutex, atomic::AtomicU8};

#[derive(Debug, Default, Clone, Copy)]
pub struct PoolStatistics
{
    pub created:               u64,
    pub available:             usize,
    pub in_use:                usize,
    pub refused:               u64,
    pub saturated_submissions: u64,
    pub discarded_profiles:    u64,
}
#[derive(Debug, Default)]
pub(super) struct QueryPool
{
    limit:     Option<usize>,
    free:      Vec<Block>,
    pub stats: PoolStatistics,
}
#[derive(Debug)]
pub(super) struct Block
{
    pub id:       QueryBlockId,
    pub queries:  wgpu::QuerySet,
    pub resolve:  wgpu::Buffer,
    pub readback: wgpu::Buffer,
    pub used:     u32,
    pub ready:    Arc<AtomicU8>,
}
fn create(device: &wgpu::Device, count: u32) -> Block
{
    let queries = device.create_query_set(&wgpu::QuerySetDescriptor
        {
            label: Some("Velum timestamps"),
            ty:    wgpu::QueryType::Timestamp,
            count,
        });
    let buffer = |usage|
    {
        device.create_buffer(&wgpu::BufferDescriptor
            {
                label: Some("Velum timestamps"),
                size:  u64::from(count) * 8,
                usage,
                mapped_at_creation: false,
            })
    };
    use wgpu::BufferUsages as U;
    Block
    {
        id: next_block(),
        queries,
        resolve:  buffer(U::QUERY_RESOLVE | U::COPY_SRC),
        readback: buffer(U::COPY_DST | U::MAP_READ),
        used:     0,
        ready:    Arc::default(),
    }
}
pub(super) fn remaining(b: &Block) -> u32
{
    b.queries.count() - b.used
}
fn reserve(used: &mut u32, capacity: u32) -> Option<TimestampPair>
{
    if capacity.checked_sub(*used)? < 2
    {
        return None;
    }
    let start = *used;
    *used += 2;
    Some(TimestampPair
        {
            start,
            end: start + 1
        })
}
pub(super) fn pair(b: &mut Block) -> Option<TimestampPair>
{
    reserve(&mut b.used, b.queries.count())
}

// Reserve capacity under the pool lock. Device calls run after releasing it.
pub(super) fn acquire(pool: &Mutex<QueryPool>, device: &wgpu::Device, c: GpuProfilingConfig) -> Option<Block>
{
    let max_size = device.limits().max_buffer_size;
    let mut p    = pool.lock().ok()?;
    let limit    = p.limit.unwrap_or(c.max_query_blocks);
    let count    = c.queries_per_block;
    if p.stats.in_use >= limit
        || u64::from(count) * 8 > max_size
    {
        p.stats.refused += 1;
        return None;
    }
    p.stats.in_use += 1;
    if let Some(i) = p.free.iter().position(|b| b.queries.count() == count)
    {
        return Some(p.free.swap_remove(i));
    }
    let retired = if p.free.len() + p.stats.in_use > limit
    {
        p.free.pop()
    }
    else
    {
        None
    };
    p.stats.created += 1;
    drop(p);
    drop(retired);
    let block=create(device,count);
    crate::velum_operation!(query_blocks_created);
    Some(block)
}
pub(super) fn release(pool: &Mutex<QueryPool>, blocks: Vec<Block>, reusable: bool)
{
    if let Ok(mut p) = pool.lock()
    {
        p.stats.in_use -= blocks.len();
        if reusable
        {
            for mut b in blocks
            {
                b.used = 0;
                b.ready.store(0, std::sync::atomic::Ordering::Relaxed);
                if p.free.len() + p.stats.in_use < p.limit.unwrap_or(usize::MAX)
                {
                    p.free.push(b);
                }
            }
        }
    }
}
pub(crate) fn resize_pool(c: &crate::backend::context::Context, limit: usize)
{
    let mut p = c.gpu.pool.lock().unwrap();
    p.limit = Some(limit);
    let available = limit.saturating_sub(p.stats.in_use);
    if p.free.len() > available
    {
        let excess = p.free.split_off(available);
        drop(p);
        drop(excess);
    }
}
pub fn statistics(context: &crate::backend::context::Context) -> PoolStatistics
{
    let p = context.gpu.pool.lock().unwrap_or_else(|e| e.into_inner());
    PoolStatistics
    {
        available: p.free.len(),
        ..p.stats
    }
}
#[cfg(test)]
mod tests
{
    use super::*;
    #[test]
    fn atomic_pairs()
    {
        let mut used = 0;
        for i in 0..64
        {
            assert_eq!(
                reserve(&mut used, 128),
                Some(TimestampPair {
                    start: i * 2,
                    end: i * 2 + 1
                })
            );
        }
        assert_eq!(reserve(&mut used, 128), None);
        assert_eq!(used, 128);
    }
}
