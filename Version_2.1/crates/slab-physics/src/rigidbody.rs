use slab_math::{Quat, Vec3};
use crate::{SpatialGrid, StructuralGraph};

#[derive(Clone, Debug)]
pub struct RigidBody {
    pub pos: Vec3,
    pub prev_pos: Vec3,
    pub vel: Vec3,
    pub rot: Quat,
    pub prev_rot: Quat,
    pub ang_vel: Vec3,
    pub half_extents: Vec3,
    pub inv_mass: f32,
    pub restitution: f32,
    pub life: f32,
    pub crush_lethal: bool,
    pub kicked_by_player: bool,
    pub tint: [f32; 3],
    pub tri_offset: [f32; 3],
    pub is_slab_chunk: bool,
}

impl RigidBody {
    pub fn snapshot(&mut self) {
        self.prev_pos = self.pos;
        self.prev_rot = self.rot;
    }
}

/// Steps falling slabs and kickable concrete rubble against active static slabs.
pub fn step_rigid_bodies(
    bodies: &mut [RigidBody],
    graph: &StructuralGraph,
    grid: &SpatialGrid,
    dt: f32,
) {
    let mut candidates = Vec::with_capacity(16);
    for b in bodies.iter_mut() {
        b.life -= dt;
        b.vel.y -= 21.0 * dt;
        b.pos += b.vel * dt;
        b.rot = b.rot.integrate(b.ang_vel, dt);

        let hx = b.half_extents.x.max(0.18);
        let hy = b.half_extents.y.max(0.18);
        let hz = b.half_extents.z.max(0.18);
        let he = Vec3::new(hx, hy, hz);
        let query = slab_math::Aabb::from_center_half(b.pos, he);
        grid.query_aabb(query, &mut candidates);
        for &si in &candidates {
            let node = &graph.nodes[si as usize];
            if node.collapsed { continue; }
            let sb = node.bounds;
            let aabb = slab_math::Aabb::from_center_half(b.pos, he);
            if aabb.intersects(sb) {
                let ox_l = aabb.max.x - sb.min.x;
                let ox_r = sb.max.x - aabb.min.x;
                let oy_b = aabb.max.y - sb.min.y;
                let oy_t = sb.max.y - aabb.min.y;
                let oz_n = aabb.max.z - sb.min.z;
                let oz_f = sb.max.z - aabb.min.z;

                let min_x = ox_l.min(ox_r);
                let min_y = oy_b.min(oy_t);
                let min_z = oz_n.min(oz_f);

                if min_y <= min_x && min_y <= min_z {
                    if oy_t < oy_b {
                        b.pos.y = sb.max.y + hy;
                        if b.vel.y < -1.0 {
                            b.vel.y = -b.vel.y * b.restitution;
                            b.vel.x *= 0.72;
                            b.vel.z *= 0.72;
                            b.ang_vel *= 0.68;
                        } else {
                            b.vel.y = 0.0;
                            b.vel.x *= 0.85;
                            b.vel.z *= 0.85;
                            b.ang_vel *= 0.72;
                        }
                        if b.vel.length_sq() < 2.2 {
                            b.crush_lethal = false;
                            b.kicked_by_player = false;
                        }
                    } else {
                        b.pos.y = sb.min.y - hy;
                        b.vel.y = -b.vel.y * b.restitution;
                    }
                } else if min_x <= min_z {
                    if ox_l < ox_r { b.pos.x = sb.min.x - hx; } else { b.pos.x = sb.max.x + hx; }
                    b.vel.x = -b.vel.x * b.restitution;
                } else {
                    if oz_n < oz_f { b.pos.z = sb.min.z - hz; } else { b.pos.z = sb.max.z + hz; }
                    b.vel.z = -b.vel.z * b.restitution;
                }
            }
        }
    }
}
