use std::collections::VecDeque;
use slab_ecs::EntityId;
use slab_math::Aabb;

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct SlabId(pub u32);

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum SlabRole {
    Foundation = 0,
    LoadPillar = 1,
    WeakPillar = 2,
    Ceiling = 3,
    Catwalk = 4,
    OuterWall = 5,
    WeakWall = 6,
}

impl SlabRole {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Foundation,
            1 => Self::LoadPillar,
            2 => Self::WeakPillar,
            3 => Self::Ceiling,
            4 => Self::Catwalk,
            5 => Self::OuterWall,
            6 => Self::WeakWall,
            _ => Self::Foundation,
        }
    }
    pub fn is_destructible(self) -> bool {
        matches!(self, Self::WeakPillar | Self::WeakWall | Self::Ceiling)
    }
    pub fn is_rooted(self) -> bool {
        matches!(self, Self::Foundation | Self::OuterWall | Self::LoadPillar)
    }
}

#[derive(Clone, Debug)]
pub struct SlabNode {
    pub id: SlabId,
    pub entity: EntityId,
    pub bounds: Aabb,
    pub role: SlabRole,
    pub integrity: f32,
    pub max_hp: f32,
    pub mass_kg: f32,
    pub tint: [f32; 3],
    pub hazard_band: bool,
    pub grounded: bool,
    pub collapsed: bool,
    pub stress_pulse: f32,
    pub supports: Vec<u32>,     // Slabs supported BY this slab (above)
    pub supported_by: Vec<u32>, // Slabs holding this slab up (below)
}

#[derive(Clone, Debug)]
pub struct CollapseResult {
    pub shattered: SlabId,
    pub detached_slabs: Vec<SlabId>,
    pub spawned_rubble: u8,
}

#[derive(Default)]
pub struct StructuralGraph {
    pub nodes: Vec<SlabNode>,
}

impl StructuralGraph {
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
    }

    pub fn add_slab(
        &mut self,
        bounds: Aabb,
        role: SlabRole,
        max_hp: f32,
        tint: [f32; 3],
        hazard_band: bool,
    ) -> SlabId {
        let id = SlabId(self.nodes.len() as u32);
        let size = bounds.size();
        let mass_kg = (size.x * size.y * size.z * 2400.0).max(120.0);
        self.nodes.push(SlabNode {
            id,
            entity: EntityId::INVALID,
            bounds,
            role,
            integrity: 1.0,
            max_hp: max_hp.max(1.0),
            mass_kg,
            tint,
            hazard_band,
            grounded: role.is_rooted(),
            collapsed: false,
            stress_pulse: 0.0,
            supports: Vec::new(),
            supported_by: Vec::new(),
        });
        id
    }

    pub fn add_support(&mut self, below: SlabId, above: SlabId) {
        let bi = below.0 as usize;
        let ai = above.0 as usize;
        if bi == ai || bi >= self.nodes.len() || ai >= self.nodes.len() {
            return;
        }
        if !self.nodes[bi].supports.contains(&above.0) {
            self.nodes[bi].supports.push(above.0);
        }
        if !self.nodes[ai].supported_by.contains(&below.0) {
            self.nodes[ai].supported_by.push(below.0);
        }
    }

    /// Recomputes grounding via BFS from all intact rooted slabs.
    pub fn verify_all_grounded(&self) -> bool {
        let mut reachable = vec![false; self.nodes.len()];
        let mut q = VecDeque::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if !n.collapsed && (n.grounded || n.role.is_rooted()) {
                reachable[i] = true;
                q.push_back(i);
            }
        }
        while let Some(cur) = q.pop_front() {
            for &up in &self.nodes[cur].supports {
                let ui = up as usize;
                if ui < self.nodes.len() && !self.nodes[ui].collapsed && !reachable[ui] {
                    reachable[ui] = true;
                    q.push_back(ui);
                }
            }
        }
        self.nodes
            .iter()
            .enumerate()
            .all(|(i, n)| n.collapsed || reachable[i])
    }

    /// Applies damage to a slab. Returns CollapseResult when shattered or detached.
    pub fn damage_slab(&mut self, id: SlabId, dmg: f32) -> Option<CollapseResult> {
        let idx = id.0 as usize;
        if idx >= self.nodes.len() {
            return None;
        }
        if self.nodes[idx].collapsed || !self.nodes[idx].role.is_destructible() {
            if let Some(n) = self.nodes.get_mut(idx) {
                n.stress_pulse = (n.stress_pulse + 0.35).min(1.0);
            }
            return None;
        }
        let max_hp = self.nodes[idx].max_hp;
        self.nodes[idx].integrity = (self.nodes[idx].integrity - dmg / max_hp).max(0.0);
        self.nodes[idx].stress_pulse = 1.0;

        // Stress-highlight overhead slabs as warning cue.
        let ups: Vec<u32> = self.nodes[idx].supports.clone();
        for u in ups {
            if let Some(un) = self.nodes.get_mut(u as usize) {
                un.stress_pulse = (un.stress_pulse + 0.65).min(1.0);
            }
        }

        if self.nodes[idx].integrity > 0.001 {
            return None;
        }

        self.nodes[idx].collapsed = true;
        self.nodes[idx].integrity = 0.0;

        // BFS from rooted intact slabs to find newly unsupported slabs.
        let mut reachable = vec![false; self.nodes.len()];
        let mut q = VecDeque::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if !n.collapsed && (n.role.is_rooted() || (n.supported_by.is_empty() && n.grounded)) {
                reachable[i] = true;
                q.push_back(i);
            }
        }
        while let Some(cur) = q.pop_front() {
            for &up in &self.nodes[cur].supports {
                let ui = up as usize;
                if ui < self.nodes.len() && !self.nodes[ui].collapsed && !reachable[ui] {
                    reachable[ui] = true;
                    q.push_back(ui);
                }
            }
        }

        let mut detached = Vec::new();
        for (i, n) in self.nodes.iter_mut().enumerate() {
            if !n.collapsed && !reachable[i] {
                n.collapsed = true;
                n.integrity = 0.0;
                detached.push(n.id);
            }
        }

        let rubble = if self.nodes[idx].role == SlabRole::WeakPillar { 7 } else { 5 };
        Some(CollapseResult {
            shattered: id,
            detached_slabs: detached,
            spawned_rubble: rubble,
        })
    }

    pub fn decay_stress(&mut self, dt: f32) {
        for n in &mut self.nodes {
            if n.stress_pulse > 0.0 {
                n.stress_pulse = (n.stress_pulse - dt * 2.2).max(0.0);
            }
        }
    }
}
