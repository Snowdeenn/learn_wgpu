use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphResourceLifeTime
{
    pub first: usize,
    pub last:  usize,
}

impl GraphResourceLifeTime
{
    pub fn new(position: usize) -> Self
    {
        Self
        {
            first: position,
            last:  position,
        }
    }
    pub fn extend(&mut self, position: usize)
    {
        self.first = self.first.min(position);
        self.last  = self.last.max(position);
    }
    pub fn merge(mut self, other: Self) -> Self
    {
        self.extend(other.first);
        self.extend(other.last);
        self
    }
    pub fn intersection(self, other: Self) -> Option<Self>
    {
        let first = self.first.max(other.first);
        let last  = self.last.min(other.last);
        (first <= last).then_some(Self
            {
                first,
                last
            })
    }
    pub fn overlaps(self, other: Self) -> bool
    {
        self.intersection(other).is_some()
    }
    pub fn duration(self) -> usize
    {
        self
            .last
            .checked_sub(self.first)
            .map_or(0, |n| n.saturating_add(1))
    }
    pub fn contains(self, position: usize) -> bool
    {
        (self.first..=self.last).contains(&position)
    }
}

#[derive(Default)]
pub struct ResourceLifeTimes
{
    pub versions:  HashMap<ResourceId, GraphResourceLifeTime>,
    pub resources: HashMap<Handle<GraphResource>, GraphResourceLifeTime>,
}

impl std::ops::Deref for ResourceLifeTimes
{
    type Target = HashMap<ResourceId, GraphResourceLifeTime>;
    fn deref(&self) -> &Self::Target
    {
        &self.versions
    }
}

pub(super) fn analyze(graph: &RenderGraph, order: &[Handle<RenderNode>]) -> ResourceLifeTimes
{
    let mut result = ResourceLifeTimes::default();
    let mut touch = |id, position|
    {
        result
            .versions
            .entry(id)
            .or_insert(GraphResourceLifeTime::new(position))
            .extend(position);
        result
            .resources
            .entry(graph.versions[id].handle)
            .or_insert(GraphResourceLifeTime::new(position))
            .extend(position);
    };
    for (position, &handle) in order.iter().enumerate()
    {
        let node = &graph.nodes[handle];
        for &id in node.read.iter().chain(&node.write)
        {
            touch(id, position);
        }
    }
    for &id in &graph.output
    {
        touch(id, order.len());
    }
    result
}
