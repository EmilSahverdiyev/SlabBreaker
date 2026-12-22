use crate::EntityId;

const NONE: u32 = u32::MAX;

pub struct SparseSet<T> {
    dense: Vec<T>,
    entities: Vec<EntityId>,
    sparse: Vec<u32>,
}

impl<T> Default for SparseSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> SparseSet<T> {
    pub fn new() -> Self {
        Self { dense: Vec::new(), entities: Vec::new(), sparse: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.dense.len()
    }

    pub fn is_empty(&self) -> bool {
        self.dense.is_empty()
    }

    pub fn insert(&mut self, e: EntityId, val: T) -> Option<T> {
        let idx = e.index as usize;
        if idx >= self.sparse.len() {
            self.sparse.resize(idx + 1, NONE);
        }
        let slot = self.sparse[idx];
        if slot != NONE {
            let si = slot as usize;
            if self.entities[si] == e {
                return Some(std::mem::replace(&mut self.dense[si], val));
            }
        }
        let new_slot = self.dense.len() as u32;
        self.sparse[idx] = new_slot;
        self.entities.push(e);
        self.dense.push(val);
        None
    }

    pub fn remove(&mut self, e: EntityId) -> Option<T> {
        let idx = e.index as usize;
        if idx >= self.sparse.len() {
            return None;
        }
        let slot = self.sparse[idx];
        if slot == NONE {
            return None;
        }
        let si = slot as usize;
        if self.entities[si] != e {
            return None;
        }
        self.sparse[idx] = NONE;
        let last = self.dense.len() - 1;
        let removed = self.dense.swap_remove(si);
        self.entities.swap_remove(si);
        if si != last {
            let moved_entity = self.entities[si];
            self.sparse[moved_entity.index as usize] = si as u32;
        }
        Some(removed)
    }

    #[inline]
    pub fn get(&self, e: EntityId) -> Option<&T> {
        let slot = *self.sparse.get(e.index as usize)?;
        if slot == NONE {
            return None;
        }
        let si = slot as usize;
        if self.entities[si] == e { Some(&self.dense[si]) } else { None }
    }

    #[inline]
    pub fn get_mut(&mut self, e: EntityId) -> Option<&mut T> {
        let slot = *self.sparse.get(e.index as usize)?;
        if slot == NONE {
            return None;
        }
        let si = slot as usize;
        if self.entities[si] == e { Some(&mut self.dense[si]) } else { None }
    }

    pub fn iter(&self) -> impl Iterator<Item = (EntityId, &T)> {
        self.entities.iter().copied().zip(self.dense.iter())
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (EntityId, &mut T)> {
        self.entities.iter().copied().zip(self.dense.iter_mut())
    }

    pub fn clear(&mut self) {
        self.dense.clear();
        self.entities.clear();
        self.sparse.clear();
    }
}
