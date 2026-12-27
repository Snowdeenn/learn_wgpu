use std::{
    cmp::Ordering, fmt, hash::{Hash, Hasher}, marker::PhantomData, ops::{Index, IndexMut},
};

pub struct Handle<Tag>
{
    index:      usize,
    generation: u32,
    _marker:    PhantomData<Tag>,
}

impl<Tag> Copy for Handle<Tag>
{
}

impl<Tag> Clone for Handle<Tag>
{
    fn clone(&self) -> Self
    {
        *self
    }
}

impl<Tag> PartialEq for Handle<Tag>
{
    fn eq(&self, other: &Self) -> bool
    {
        self.index
        == other.index
        && self.generation
        == other.generation
    }
}

impl<Tag> Eq for Handle<Tag>
{
}

impl<Tag> PartialOrd for Handle<Tag>
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering>
    {
        Some(self.cmp(other))
    }
}

impl<Tag> Ord for Handle<Tag>
{
    fn cmp(&self, other: &Self) -> Ordering
    {
        (self.index, self.generation).cmp(&(other.index, other.generation))
    }
}

impl<Tag> Hash for Handle<Tag>
{
    fn hash<H: Hasher>(&self, state: &mut H)
    {
        self.index.hash(state);
        self.generation.hash(state);
    }
}

impl<Tag> fmt::Debug for Handle<Tag>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        f
            .debug_struct("Handle")
            .field("index", &self.index)
            .field("generation", &self.generation)
            .finish()
    }
}

pub struct Slot
{
    generation: u32,
    state:      SlotState,
}

enum SlotState
{
    Free
    {
        next: Option<usize>
    },
    Occupied
    {
        dense_index: usize
    },
}

pub struct DenseArena<D, Tag = D>
{
    sparse:          Vec<Slot>,
    dense:           Vec<D>,
    dense_to_sparse: Vec<usize>,
    free_head:       Option<usize>,
    _marker:         std::marker::PhantomData<Tag>,
}

impl<D, Tag> DenseArena<D, Tag>
{
    pub const fn new() -> Self
    {
        Self
        {
            sparse:          Vec::new(),
            dense:           Vec::new(),
            dense_to_sparse: Vec::new(),
            free_head:       None,
            _marker:         std::marker::PhantomData
        }
    }

    pub const fn len(&self) -> usize
    {
        self.dense.len()
    }

    pub const fn is_empty(&self) -> bool
    {
        self.dense.is_empty()
    }

    /// Returns the number of values the arena can hold without reallocating.

    pub const fn capacity(&self) -> usize
    {
        let sparse  = self.sparse.capacity();
        let dense   = self.dense.capacity();
        let mapping = self.dense_to_sparse.capacity();
        let capacity = if sparse < dense
        {
            sparse
        }
        else
        {
            dense
        };

        if capacity < mapping
        {
            capacity
        }
        else
        {
            mapping
        }
    }

    pub const fn contains(&self, handle: Handle<Tag>) -> bool
    {
        self.get(handle).is_some()
    }

    pub const fn as_slice(&self) -> &[D]
    {
        self.dense.as_slice()
    }

    pub const fn as_mut_slice(&mut self) -> &mut [D]
    {
        self.dense.as_mut_slice()
    }

    fn handle_at(&self, dense_index: usize) -> Handle<Tag>
    {
        let index = self.dense_to_sparse[dense_index];
        Handle
        {
            index,
            generation: self.sparse[index].generation,
            _marker:    PhantomData
        }
    }

    /// Iterates over live handles in dense order.

    pub fn handles(&self) -> impl Iterator<Item = Handle<Tag>>
    {
        (0..self.len()).map(|index| self.handle_at(index))
    }

    /// Iterates over live handles and their values in dense order.

    pub fn entries(&self) -> impl Iterator<Item = (Handle<Tag>, &D)>
    {
        self.handles().zip(self.as_slice())
    }

    /// Keeps the entries accepted by the predicate.

    /// Removing an entry may move the last entry into its place.

    pub fn retain(&mut self, mut f: impl FnMut(Handle<Tag>, &mut D) -> bool)
    {
        let mut index = 0;
        while index < self.len()
        {
            let handle = self.handle_at(index);
            if f(handle, &mut self.dense[index])
            {
                index += 1;
            }
            else
            {
                drop(self.remove(handle));
            }
        }
    }

    const fn is_handle_valid(&self, handle: Handle<Tag>) -> bool
    {
        if handle.index >= self.sparse.len()
        {
            return false;
        }

        let slot = &self.sparse.as_slice()[handle.index];
        slot.generation == handle.generation
    }

    pub fn insert(&mut self, value: D) -> Handle<Tag>
    {
        let sparse_index = match self.free_head
        {
            Some(idx) =>
            {
                let slot = &self.sparse[idx];

                match slot.state
                {
                    SlotState::Free { next }   => self.free_head = next,
                    SlotState::Occupied { .. } => unreachable!("free_head shouldn't point to an occupied slot"),
                }

                idx
            },
            None =>
            {
                let idx = self.sparse.len();
                self
                    .sparse
                    .push(Slot
                    {
                        generation: 0,
                        state: SlotState::Free
                        {
                            next: None
                        }
                    });

                idx
            }
        };

        let dense_index = self.dense.len();
        let slot        = &mut self.sparse[sparse_index];
        slot.state = SlotState::Occupied
        {
            dense_index
        };
        slot.generation = slot.generation.wrapping_add(1);

        self.dense.push(value);
        self.dense_to_sparse.push(sparse_index);

        Handle
        {
            index:      sparse_index,
            generation: slot.generation,
            _marker:    std::marker::PhantomData
        }
    }

    pub fn remove(&mut self, handle: Handle<Tag>) -> Option<D>
    {
        if !self.is_handle_valid(handle)
        {
            return None;
        }

        let sparse_index = handle.index;
        let slot         = self.sparse.get(sparse_index)?;

        let dense_index = match slot.state
        {
            SlotState::Free { .. }              => return  None,
            SlotState::Occupied { dense_index } => dense_index,
        };

        let data = self.dense.swap_remove(dense_index);
        self.dense_to_sparse.swap_remove(dense_index);

        // Si le dernier élément a été déplacé, corriger son slot
        if dense_index < self.dense.len()
        {
            let move_sparse_index = self.dense_to_sparse[dense_index];
            self.sparse[move_sparse_index].state = SlotState::Occupied
            {
                dense_index
            };
        }

        self.sparse[sparse_index].state = SlotState::Free
        {
            next: self.free_head
        };
        self.free_head = Some(sparse_index);


        Some(data)
    }
    pub fn try_map<U, E>(self, f: impl FnMut(D) -> Result<U, E>,) -> Result<DenseArena<U, Tag>, E>
    {
        let Self
        {
            sparse,
            dense,
            dense_to_sparse,
            free_head,
            _marker,
        } = self;

        let dense = dense
            .into_iter()
            .map(f)
            .collect::<Result<Vec<U>, E>>()?;

        Ok(DenseArena
            {
                sparse,
                dense,
                dense_to_sparse,
                free_head,
                _marker,
            })
    }
    pub const fn get(&self, handle: Handle<Tag>) -> Option<&D>
    {
        if !self.is_handle_valid(handle)
        {
            return None;
        }
        let slot = &self.sparse.as_slice()[handle.index];
        let SlotState::Occupied { dense_index } = slot.state else
        {
            return None;
        };
        Some(&self.dense.as_slice()[dense_index])
    }

    pub const fn get_mut(&mut self, handle: Handle<Tag>) -> Option<&mut D>
    {
        if !self.is_handle_valid(handle)
        {
            return None;
        }

        let slot = &self.sparse.as_slice()[handle.index];
        let SlotState::Occupied { dense_index } = slot.state else
        {
            return None;
        };
        Some(&mut self.dense.as_mut_slice()[dense_index])
    }
}

impl<D, Tag> Default for DenseArena<D, Tag>
{
    fn default() -> Self
    {
        Self::new()
    }
}

impl<D: fmt::Debug, Tag> fmt::Debug for DenseArena<D, Tag>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        f.debug_map().entries(self.entries()).finish()
    }
}

impl<D, Tag> Extend<D> for DenseArena<D, Tag>
{
    fn extend<I: IntoIterator<Item = D>>(&mut self, iter: I)
    {
        for value in iter
        {
            self.insert(value);
        }
    }
}

impl<D, Tag> FromIterator<D> for DenseArena<D, Tag>
{
    fn from_iter<I: IntoIterator<Item = D>>(iter: I) -> Self
    {
        let mut arena = Self::new();
        arena.extend(iter);
        arena
    }
}

impl<D, Tag> AsRef<[D]> for DenseArena<D, Tag>
{
    fn as_ref(&self) -> &[D]
    {
        self.as_slice()
    }
}

impl<D, Tag> Index<Handle<Tag>> for DenseArena<D, Tag>
{
    type Output = D;

    fn index(&self, index: Handle<Tag>) -> &Self::Output
    {
        self.get(index).expect(&format!("Invalid Handle {index:?}"))
    }
}

impl<D, Tag> IndexMut<Handle<Tag>> for DenseArena<D, Tag>
{
    fn index_mut(&mut self, index: Handle<Tag>) -> &mut Self::Output
    {
        self.get_mut(index).expect(&format!("Invalid Handle {index:?}"))
    }
}

impl<'a, D, Tag> IntoIterator for &'a DenseArena<D, Tag>
{
    type Item = &'a D;
    type IntoIter = std::slice::Iter<'a, D>;

    fn into_iter(self) -> Self::IntoIter
    {
        self.dense.iter()
    }
}

impl<'a, D, Tag> IntoIterator for &'a mut DenseArena<D, Tag>
{
    type Item = &'a mut D;
    type IntoIter = std::slice::IterMut<'a, D>;

    fn into_iter(self) -> Self::IntoIter
    {
        self.dense.iter_mut()
    }
}

impl<D, Tag> IntoIterator for DenseArena<D, Tag>
{
    type Item = D;
    type IntoIter = std::vec::IntoIter<D>;

    fn into_iter(self) -> Self::IntoIter
    {
        self.dense.into_iter()
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    enum TestTag
    {
    }

    type Arena = DenseArena<i32, TestTag>;

    #[test]
    fn retain_preserves_live_handles()
    {
        let mut arena: Arena  = [10, 20, 30, 40].into_iter().collect();
        let handles:   Vec<_> = arena.handles().collect();

        arena.retain(|_, value|
            {
                *value += 1;
                *value == 21 || *value == 41
            });

        assert_eq!(arena.len(), 2);
        assert!(!arena.contains(handles[0]));
        assert!(!arena.contains(handles[2]));
        assert_eq!(arena.get(handles[1]), Some(&21));
        assert_eq!(arena.get(handles[3]), Some(&41));
        assert!(arena.entries().all(|(handle, value)| arena.get(handle) == Some(value)));

        arena.extend([50, 60]);
        assert_eq!(arena.as_ref(), &[41, 21, 50, 60]);
        assert!(!arena.contains(handles[0]));
        assert!(!arena.contains(handles[2]));
    }

    #[test]
    fn insert_and_get()
    {
        let mut arena = Arena::new();

        let handle = arena.insert(42);

        assert_eq!(arena.get(handle), Some(&42));
    }

    #[test]
    fn insert_multiple()
    {
        let mut arena = Arena::new();

        let a = arena.insert(10);
        let b = arena.insert(20);
        let c = arena.insert(30);

        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_ne!(b, c);

        assert_eq!(arena.get(a), Some(&10));
        assert_eq!(arena.get(b), Some(&20));
        assert_eq!(arena.get(c), Some(&30));
    }

    #[test]
    fn get_mut()
    {
        let mut arena = Arena::new();

        let handle = arena.insert(42);

        *arena.get_mut(handle).unwrap() = 100;

        assert_eq!(arena.get(handle), Some(&100));
    }

    #[test]
    fn remove()
    {
        let mut arena = Arena::new();

        let handle = arena.insert(42);

        assert_eq!(arena.remove(handle), Some(42));
        assert_eq!(arena.get(handle), None);
        assert_eq!(arena.get_mut(handle), None);
    }

    #[test]
    fn remove_twice()
    {
        let mut arena = Arena::new();

        let handle = arena.insert(42);

        assert_eq!(arena.remove(handle), Some(42));
        assert_eq!(arena.remove(handle), None);
    }

    #[test]
    fn remove_first()
    {
        let mut arena = Arena::new();

        let a = arena.insert(10);
        let b = arena.insert(20);
        let c = arena.insert(30);

        assert_eq!(arena.remove(a), Some(10));

        assert_eq!(arena.get(a), None);
        assert_eq!(arena.get(b), Some(&20));
        assert_eq!(arena.get(c), Some(&30));
    }

    #[test]
    fn remove_middle()
    {
        let mut arena = Arena::new();

        let a = arena.insert(10);
        let b = arena.insert(20);
        let c = arena.insert(30);

        assert_eq!(arena.remove(b), Some(20));

        assert_eq!(arena.get(a), Some(&10));
        assert_eq!(arena.get(b), None);
        assert_eq!(arena.get(c), Some(&30));
    }

    #[test]
    fn remove_last()
    {
        let mut arena = Arena::new();

        let a = arena.insert(10);
        let b = arena.insert(20);
        let c = arena.insert(30);

        assert_eq!(arena.remove(c), Some(30));

        assert_eq!(arena.get(a), Some(&10));
        assert_eq!(arena.get(b), Some(&20));
        assert_eq!(arena.get(c), None);
    }

    #[test]
    fn mutate_after_swap_remove()
    {
        let mut arena = Arena::new();

        let a = arena.insert(10);
        let b = arena.insert(20);
        let c = arena.insert(30);

        arena.remove(a);

        *arena.get_mut(c).unwrap() = 300;

        assert_eq!(arena.get(b), Some(&20));
        assert_eq!(arena.get(c), Some(&300));
    }

    #[test]
    fn remove_after_swap_remove()
    {
        let mut arena = Arena::new();

        let a = arena.insert(10);
        let b = arena.insert(20);
        let c = arena.insert(30);

        assert_eq!(arena.remove(a), Some(10));
        assert_eq!(arena.remove(c), Some(30));
        assert_eq!(arena.remove(b), Some(20));

        assert_eq!(arena.get(a), None);
        assert_eq!(arena.get(b), None);
        assert_eq!(arena.get(c), None);
    }

    #[test]
    fn stale_handle_after_reinsertion()
    {
        let mut arena = Arena::new();

        let old = arena.insert(10);

        arena.remove(old);

        let new = arena.insert(20);

        assert_ne!(old, new);

        assert_eq!(arena.get(old), None);
        assert_eq!(arena.get_mut(old), None);
        assert_eq!(arena.remove(old), None);

        assert_eq!(arena.get(new), Some(&20));
    }

    #[test]
    fn repeated_reinsertion()
    {
        let mut arena         = Arena::new();
        let mut stale_handles = Vec::new();

        for value in 0..1000
        {
            let handle = arena.insert(value);

            for &stale in &stale_handles
            {
                assert_ne!(handle, stale);
                assert_eq!(arena.get(stale), None);
            }

            assert_eq!(arena.get(handle), Some(&value));
            assert_eq!(arena.remove(handle), Some(value));

            stale_handles.push(handle);
        }
    }

    #[test]
    fn remove_all_and_reinsert()
    {
        let mut arena = Arena::new();

        let handles: Vec<_> = (0..100)
            .map(|value| arena.insert(value))
            .collect();

        for (value, &handle) in handles.iter().enumerate()
        {
            assert_eq!(arena.remove(handle), Some(value as i32));
        }

        for value in 100..200
        {
            let handle = arena.insert(value);

            assert_eq!(arena.get(handle), Some(&value));
        }

        for handle in handles
        {
            assert_eq!(arena.get(handle), None);
            assert_eq!(arena.get_mut(handle), None);
            assert_eq!(arena.remove(handle), None);
        }
    }

    #[test]
    fn handles_survive_growth()
    {
        let mut arena = Arena::new();

        let handles: Vec<_> = (0..10_000)
            .map(|value| arena.insert(value))
            .collect();

        for (value, handle) in handles.into_iter().enumerate()
        {
            assert_eq!(arena.get(handle), Some(&(value as i32)));
        }
    }

    #[test]
    fn non_copy_data()
    {
        let mut arena = DenseArena::<String, TestTag>::new();

        let handle = arena.insert(String::from("Hello"));

        arena.get_mut(handle).unwrap().push_str(" World");

        assert_eq!(
            arena.remove(handle),
            Some(String::from("Hello World"))
        );

        assert_eq!(arena.get(handle), None);
    }

    #[test]
    fn zero_sized_data()
    {
        let mut arena = DenseArena::<(), TestTag>::new();

        let a = arena.insert(());
        let b = arena.insert(());

        assert_ne!(a, b);

        assert_eq!(arena.remove(a), Some(()));
        assert_eq!(arena.get(a), None);
        assert_eq!(arena.get(b), Some(&()));
    }

    #[test]
    fn const_new()
    {
        const EMPTY: Arena = Arena::new();

        let mut arena = EMPTY;
        let handle    = arena.insert(42);

        assert_eq!(arena.get(handle), Some(&42));
    }

    #[test]
    fn stress_test()
    {
        let mut arena  = Arena::new();
        let mut active = Vec::new();
        let mut stale  = Vec::new();

        for round in 0..100
        {
            for i in 0..100
            {
                let value  = round * 100 + i;
                let handle = arena.insert(value);

                active.push((handle, value));
            }

            let mut i = 0;

            while i < active.len()
            {
                if i % 3 == 0
                {
                    let (handle, value) = active.swap_remove(i);

                    assert_eq!(arena.remove(handle), Some(value));

                    stale.push(handle);
                }
                else
                {
                    i += 1;
                }
            }

            for (handle, value) in &mut active
            {
                assert_eq!(arena.get(*handle), Some(&*value));

                *value                           += 1;
                *arena.get_mut(*handle).unwrap() += 1;

                assert_eq!(arena.get(*handle), Some(&*value));
            }

            for &handle in &stale
            {
                assert_eq!(arena.get(handle), None);
                assert_eq!(arena.get_mut(handle), None);
                assert_eq!(arena.remove(handle), None);
            }
        }

        for (handle, value) in active
        {
            assert_eq!(arena.remove(handle), Some(value));
        }
    }
}
