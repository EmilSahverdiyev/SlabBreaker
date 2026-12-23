use slab_ecs::EntityId;
use slab_math::{Aabb, Ray, Vec3};
use crate::{SlabId, SpatialGrid, StructuralGraph};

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

/// Fast 3D Amanatides-Woo DDA grid raycast against active slabs using `SpatialGrid` + O(1) deduplication!
pub fn raycast_slabs(
    graph: &StructuralGraph,
    grid: &SpatialGrid,
    ray: Ray,
    max_dist: f32,
) -> Option<RayHit> {
    if max_dist <= 0.0 {
        return None;
    }
    let Some((min_c, max_c)) = grid.cell_bounds() else {
        return None;
    };

    let cs = grid.cell_size();
    // Clip ray interval to grid world bounding box so rays into empty sky exit immediately!
    let world_aabb = Aabb::new(
        Vec3::new(min_c[0] as f32 * cs, min_c[1] as f32 * cs, min_c[2] as f32 * cs),
        Vec3::new((max_c[0] + 1) as f32 * cs, (max_c[1] + 1) as f32 * cs, (max_c[2] + 1) as f32 * cs),
    );

    let (t_entry, t_exit) = match clip_ray_aabb(ray, world_aabb, max_dist) {
        Some(pair) => pair,
        None => return None,
    };

    let start_pos = ray.at(t_entry);
    let mut cx = grid.to_cell(start_pos.x).clamp(min_c[0], max_c[0]);
    let mut cy = grid.to_cell(start_pos.y).clamp(min_c[1], max_c[1]);
    let mut cz = grid.to_cell(start_pos.z).clamp(min_c[2], max_c[2]);

    let (step_x, mut t_max_x, t_delta_x) = dda_axis(ray.origin.x, ray.dir.x, cx, cs);
    let (step_y, mut t_max_y, t_delta_y) = dda_axis(ray.origin.y, ray.dir.y, cy, cs);
    let (step_z, mut t_max_z, t_delta_z) = dda_axis(ray.origin.z, ray.dir.z, cz, cs);

    let (stamp, mut dedup) = grid.next_stamp();
    let marks = &mut dedup.1;

    let mut best: Option<RayHit> = None;
    let mut cur_max = max_dist;
    let limit_t = t_exit.min(max_dist);

    // Bounded step loop guarantees termination even on pathological float edge cases
    let max_steps = ((max_c[0] - min_c[0] + 2) + (max_c[1] - min_c[1] + 2) + (max_c[2] - min_c[2] + 2)).max(64) as usize * 2;
    for _ in 0..max_steps {
        if let Some(bucket) = grid.bucket(cx, cy, cz) {
            for &id in bucket {
                let idx = id as usize;
                if idx < marks.len() {
                    if marks[idx] == stamp {
                        continue;
                    }
                    marks[idx] = stamp;
                }
                let node = &graph.nodes[idx];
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
        }

        // Next cell boundary distance
        let t_next = t_max_x.min(t_max_y).min(t_max_z);
        // Once we've found a hit strictly before entering the next cell (with tiny epsilon), we are done!
        if t_next > cur_max + 1e-4 || t_next > limit_t + 1e-4 {
            break;
        }

        if t_max_x <= t_max_y && t_max_x <= t_max_z {
            cx += step_x;
            t_max_x += t_delta_x;
            if cx < min_c[0] || cx > max_c[0] {
                break;
            }
        } else if t_max_y <= t_max_z {
            cy += step_y;
            t_max_y += t_delta_y;
            if cy < min_c[1] || cy > max_c[1] {
                break;
            }
        } else {
            cz += step_z;
            t_max_z += t_delta_z;
            if cz < min_c[2] || cz > max_c[2] {
                break;
            }
        }
    }

    best
}

#[inline]
fn dda_axis(orig: f32, dir: f32, cell: i32, cs: f32) -> (i32, f32, f32) {
    if dir > 1e-7 {
        let inv = 1.0 / dir;
        let next_b = (cell + 1) as f32 * cs;
        (1, (next_b - orig) * inv, cs * inv)
    } else if dir < -1e-7 {
        let inv = 1.0 / dir;
        let next_b = cell as f32 * cs;
        (-1, (next_b - orig) * inv, -cs * inv)
    } else {
        (0, f32::INFINITY, f32::INFINITY)
    }
}

#[inline]
fn clip_ray_aabb(ray: Ray, aabb: Aabb, max_t: f32) -> Option<(f32, f32)> {
    let mut tmin = 0.0f32;
    let mut tmax = max_t;
    for &(orig, dir, bmin, bmax) in &[
        (ray.origin.x, ray.dir.x, aabb.min.x, aabb.max.x),
        (ray.origin.y, ray.dir.y, aabb.min.y, aabb.max.y),
        (ray.origin.z, ray.dir.z, aabb.min.z, aabb.max.z),
    ] {
        if dir.abs() < 1e-7 {
            if orig < bmin || orig > bmax {
                return None;
            }
        } else {
            let inv = 1.0 / dir;
            let mut t1 = (bmin - orig) * inv;
            let mut t2 = (bmax - orig) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }
    Some((tmin, tmax))
}

/// Linear reference raycast (used in headless tests to cross-check DDA exactness).
pub fn raycast_slabs_linear(graph: &StructuralGraph, ray: Ray, max_dist: f32) -> Option<RayHit> {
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
