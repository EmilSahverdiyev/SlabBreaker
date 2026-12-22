use std::any::{Any, TypeId};
use std::collections::BTreeMap;

use crate::entity::EntityAllocator;
use crate::{EntityId, SparseSet};

pub trait Component: 'static {}
impl<T: 'static> Component for T {}

trait AnyStorage {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn remove_entity(&mut self, e: EntityId);
    fn clear(&mut self);
}

impl<T: Component> AnyStorage for SparseSet<T> {
    fn as_any(&self) -> &dyn Any { self }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }
    fn remove_entity(&mut self, e: EntityId) { let _ = self.remove(e); }
    fn clear(&mut self) { SparseSet::clear(self); }
}

pub struct World {
    alloc: EntityAllocator,
    storages: BTreeMap<TypeId, Box<dyn AnyStorage>>,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        Self { alloc: EntityAllocator::new(), storages: BTreeMap::new() }
    }

    pub fn spawn(&mut self) -> EntityId {
        self.alloc.spawn()
    }

    pub fn despawn(&mut self, e: EntityId) {
        if self.alloc.despawn(e) {
            for s in self.storages.values_mut() {
                s.remove_entity(e);
            }
        }
    }

    pub fn is_alive(&self, e: EntityId) -> bool {
        self.alloc.is_alive(e)
    }

    pub fn register<T: Component>(&mut self) {
        self.storages
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(SparseSet::<T>::new()));
    }

    pub fn insert<T: Component>(&mut self, e: EntityId, c: T) {
        if !self.is_alive(e) {
            return;
        }
        self.register::<T>();
        self.storage_mut::<T>().insert(e, c);
    }

    pub fn get<T: Component>(&self, e: EntityId) -> Option<&T> {
        let s = self.storages.get(&TypeId::of::<T>())?;
        s.as_any().downcast_ref::<SparseSet<T>>()?.get(e)
    }

    pub fn get_mut<T: Component>(&mut self, e: EntityId) -> Option<&mut T> {
        let s = self.storages.get_mut(&TypeId::of::<T>())?;
        s.as_any_mut().downcast_mut::<SparseSet<T>>()?.get_mut(e)
    }

    pub fn storage<T: Component>(&self) -> &SparseSet<T> {
        self.storages
            .get(&TypeId::of::<T>())
            .expect("component not registered")
            .as_any()
            .downcast_ref::<SparseSet<T>>()
            .unwrap()
    }

    pub fn storage_mut<T: Component>(&mut self) -> &mut SparseSet<T> {
        self.register::<T>();
        self.storages
            .get_mut(&TypeId::of::<T>())
            .unwrap()
            .as_any_mut()
            .downcast_mut::<SparseSet<T>>()
            .unwrap()
    }

    pub fn clear(&mut self) {
        self.alloc.clear();
        for s in self.storages.values_mut() {
            s.clear();
        }
    }
}
