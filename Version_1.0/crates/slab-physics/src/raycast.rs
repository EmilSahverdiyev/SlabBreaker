use slab_ecs::EntityId;
use slab_math::{Ray, Vec3};
use crate::{SlabId, StructuralGraph};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HitKind {
    Slab(SlabId),
    Entity(EntityId),
    Rubble(usize),
    Relay(u8),
}

#[derive(Copy, Clone, Debug)]
pub struct RayHit {
    pub t: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub kind: HitKind,
}

pub fn raycast_slabs(graph: &StructuralGraph, ray: Ray, max_dist: f32) -> Option<RayHit> {
    let mut best: Option<RayHit> = None;
    let mut cur_max = max_dist;
    for node in &graph.nodes {
        if node.collapsed {
            continue;
        }
        if let Some((t, normal)) = node.bounds.intersect_ray(ray, cur_max) {
            cur_max = t;
            best = Some(RayHit {
                t,
                point: ray.at(t),
                normal,
                kind: HitKind::Slab(node.id),
            });
        }
    }
    best
}
