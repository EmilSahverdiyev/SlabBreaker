#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct EntityId {
    pub index: u32,
    pub gen: u16,
}

impl EntityId {
    pub const INVALID: Self = Self { index: u32::MAX, gen: 0 };
    #[inline]
    pub fn is_valid(self) -> bool {
        self.index != u32::MAX
    }
}

pub(crate) struct EntityAllocator {
    gens: Vec<u16>,
    alive: Vec<bool>,
    free: Vec<u32>,
}

impl EntityAllocator {
    pub fn new() -> Self {
        Self { gens: Vec::new(), alive: Vec::new(), free: Vec::new() }
    }

    pub fn spawn(&mut self) -> EntityId {
        if let Some(idx) = self.free.pop() {
            self.alive[idx as usize] = true;
            EntityId { index: idx, gen: self.gens[idx as usize] }
        } else {
            let idx = self.gens.len() as u32;
            self.gens.push(1);
            self.alive.push(true);
            EntityId { index: idx, gen: 1 }
        }
    }

    pub fn despawn(&mut self, e: EntityId) -> bool {
        if !self.is_alive(e) {
            return false;
        }
        let i = e.index as usize;
        self.alive[i] = false;
        self.gens[i] = self.gens[i].wrapping_add(1).max(1);
        self.free.push(e.index);
        true
    }

    pub fn is_alive(&self, e: EntityId) -> bool {
        let i = e.index as usize;
        i < self.gens.len() && self.alive[i] && self.gens[i] == e.gen
    }

    pub fn clear(&mut self) {
        self.gens.clear();
        self.alive.clear();
        self.free.clear();
    }
}
