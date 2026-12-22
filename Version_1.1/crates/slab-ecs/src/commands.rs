use crate::{EntityId, World};

pub struct CommandBuffer {
    despawns: Vec<EntityId>,
}

impl Default for CommandBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandBuffer {
    pub fn new() -> Self {
        Self { despawns: Vec::new() }
    }
    pub fn despawn(&mut self, e: EntityId) {
        self.despawns.push(e);
    }
    pub fn flush(&mut self, world: &mut World) {
        for e in self.despawns.drain(..) {
            world.despawn(e);
        }
    }
}
