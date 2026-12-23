use slab_math::{Aabb, Vec3};
use crate::{SpatialGrid, StructuralGraph};

#[derive(Copy, Clone, Debug)]
pub struct CharacterParams {
    pub radius: f32,
    pub height: f32,
    pub move_speed: f32,
    pub ground_accel: f32,
    pub air_accel: f32,
    pub friction: f32,
    pub gravity: f32,
    pub jump_speed: f32,
    pub step_height: f32,
    pub coyote_time: f32,
    pub wall_jump_speed: f32,
    pub wall_jump_up: f32,
}

impl Default for CharacterParams {
    fn default() -> Self {
        Self {
            radius: 0.45,
            height: 1.85,
            move_speed: 10.5,
            ground_accel: 68.0,
            air_accel: 24.0,
            friction: 10.5,
            gravity: 24.0,
            jump_speed: 9.2,
            step_height: 0.58,
            coyote_time: 0.14,
            wall_jump_speed: 9.5,
            wall_jump_up: 8.6,
        }
    }
}

#[derive(Copy, Clone, Debug, Default)]
pub struct CharacterState {
    pub pos: Vec3, // Feet position
    pub vel: Vec3,
    pub grounded: bool,
    pub coyote_timer: f32,
    pub jump_buffer: f32,
    pub wall_normal: Vec3,
    pub wall_contact_timer: f32,
    pub sliding: bool,
    pub slide_timer: f32,
    pub slide_cd: f32,
    pub air_time: f32,
    pub slamming: bool,
    pub slam_timer: f32,
    pub slam_start_y: f32,
    pub slam_just_landed: f32, // > 0.0 on the exact impact tick (stores fall distance in meters)
}

impl CharacterState {
    pub fn eye_pos(&self, height: f32) -> Vec3 {
        let eye_h = if self.sliding { height * 0.52 } else { height * 0.88 };
        self.pos + Vec3::new(0.0, eye_h, 0.0)
    }
    pub fn aabb(&self, radius: f32, height: f32) -> Aabb {
        let h = if self.sliding { height * 0.62 } else { height };
        Aabb::new(
            Vec3::new(self.pos.x - radius, self.pos.y, self.pos.z - radius),
            Vec3::new(self.pos.x + radius, self.pos.y + h, self.pos.z + radius),
        )
    }
}

pub fn step_character(
    ch: &mut CharacterState,
    params: &CharacterParams,
    wish_dir: Vec3,
    jump_pressed: bool,
    slide_held: bool,
    slam_pressed: bool,
    graph: &StructuralGraph,
    grid: &SpatialGrid,
    dt: f32,
) {
    let mut wish = Vec3::new(wish_dir.x, 0.0, wish_dir.z);
    if wish.length_sq() > 1.0 {
        wish = wish.normalized();
    }

    ch.slam_just_landed = 0.0;

    if ch.slide_cd > 0.0 {
        ch.slide_cd = (ch.slide_cd - dt).max(0.0);
    }
    if jump_pressed {
        ch.jump_buffer = 0.14;
    } else if ch.jump_buffer > 0.0 {
        ch.jump_buffer = (ch.jump_buffer - dt).max(0.0);
    }

    if ch.grounded {
        ch.air_time = 0.0;
    } else {
        ch.air_time += dt;
    }

    // Ground Slam initiation: press SHIFT while airborne (distinct from grounded Slide!)
    if slam_pressed && !ch.grounded && !ch.slamming && (ch.air_time >= 0.04 || ch.pos.y > 0.55) {
        ch.slamming = true;
        ch.sliding = false;
        ch.slam_timer = 0.0;
        ch.slam_start_y = ch.pos.y;
        ch.vel.x *= 0.45;
        ch.vel.z *= 0.45;
        ch.vel.y = ch.vel.y.min(-24.0);
        ch.coyote_timer = 0.0;
        ch.jump_buffer = 0.0;
    }

    // Slide burst kick (only when grounded and not slamming)
    if slide_held && ch.grounded && !ch.sliding && !ch.slamming && ch.slide_cd <= 0.0 {
        let hvel = Vec3::new(ch.vel.x, 0.0, ch.vel.z);
        let dir = if wish.length_sq() > 0.05 {
            wish
        } else if hvel.length_sq() > 0.5 {
            hvel.normalized()
        } else {
            Vec3::ZERO
        };
        if dir.length_sq() > 0.05 {
            ch.sliding = true;
            ch.slide_timer = 0.48;
            ch.slide_cd = 0.32;
            let boost = (hvel.length() + 6.5).max(14.5).min(18.5);
            ch.vel.x = dir.x * boost;
            ch.vel.z = dir.z * boost;
        }
    }
    if ch.sliding {
        ch.slide_timer -= dt;
        if !slide_held || ch.slide_timer <= 0.0 {
            if can_stand_at(ch.pos, params.radius, params.height, graph, grid) {
                ch.sliding = false;
            } else {
                ch.slide_timer = 0.05;
            }
        }
    }

    // Coyote / wall timers
    if ch.grounded {
        ch.coyote_timer = params.coyote_time;
    } else {
        ch.coyote_timer = (ch.coyote_timer - dt).max(0.0);
    }
    if ch.wall_contact_timer > 0.0 {
        ch.wall_contact_timer = (ch.wall_contact_timer - dt).max(0.0);
    }

    // Horizontal acceleration & friction
    if ch.slamming {
        ch.slam_timer += dt;
        accel(&mut ch.vel, wish, params.move_speed * 0.45, params.air_accel * 0.65, dt);
    } else if ch.grounded {
        let fric = if ch.sliding { params.friction * 0.22 } else { params.friction };
        let drop = fric * dt;
        let speed = (ch.vel.x * ch.vel.x + ch.vel.z * ch.vel.z).sqrt();
        if speed > 0.001 {
            let new_speed = (speed - speed * drop).max(0.0);
            let s = new_speed / speed;
            ch.vel.x *= s;
            ch.vel.z *= s;
        }
        let target_speed = if ch.sliding { params.move_speed * 0.45 } else { params.move_speed };
        accel(&mut ch.vel, wish, target_speed, params.ground_accel, dt);
    } else {
        accel(&mut ch.vel, wish, params.move_speed, params.air_accel, dt);
    }

    // Jump or wall-kick (cancels slam if wall-kicking off a vertical surface!)
    if ch.jump_buffer > 0.0 {
        if ch.coyote_timer > 0.0 && !ch.slamming {
            ch.vel.y = params.jump_speed;
            if ch.sliding {
                ch.vel.x *= 1.12;
                ch.vel.z *= 1.12;
                ch.sliding = false;
            }
            ch.grounded = false;
            ch.coyote_timer = 0.0;
            ch.jump_buffer = 0.0;
        } else if ch.wall_contact_timer > 0.0 {
            let wn = ch.wall_normal;
            ch.slamming = false;
            ch.vel.x = ch.vel.x * 0.45 + wn.x * params.wall_jump_speed + wish.x * 3.5;
            ch.vel.z = ch.vel.z * 0.45 + wn.z * params.wall_jump_speed + wish.z * 3.5;
            ch.vel.y = params.wall_jump_up;
            ch.wall_contact_timer = 0.0;
            ch.jump_buffer = 0.0;
        }
    }

    // Gravity (rapid meteor descent during Ground Slam; gentler on wall-slide)
    if ch.slamming {
        ch.vel.y = (ch.vel.y - params.gravity * 2.4 * dt).clamp(-38.0, -22.0);
    } else {
        let mut grav = params.gravity;
        if !ch.grounded && ch.wall_contact_timer > 0.0 && ch.vel.y < 0.0 {
            grav *= 0.42;
        }
        ch.vel.y -= grav * dt;
    }

    // Separate-axis resolve using minimum overlap (never teleports across slab via vel sign!)
    let mut candidates = Vec::with_capacity(32);
    let h = if ch.sliding { params.height * 0.62 } else { params.height };
    let r = params.radius;
    let prev_y = ch.pos.y;
    let mut wall_hit = Vec3::ZERO;
    let mut stepped_this_tick = false;

    // X axis
    ch.pos.x += ch.vel.x * dt;
    let box_x = Aabb::new(
        Vec3::new(ch.pos.x - r, ch.pos.y + 0.04, ch.pos.z - r),
        Vec3::new(ch.pos.x + r, ch.pos.y + h, ch.pos.z + r),
    );
    grid.query_aabb(box_x.expand(Vec3::splat(0.15)), &mut candidates);
    for &si in &candidates {
        let node = &graph.nodes[si as usize];
        if node.collapsed { continue; }
        let b = node.bounds;
        let cur = Aabb::new(
            Vec3::new(ch.pos.x - r, ch.pos.y + 0.04, ch.pos.z - r),
            Vec3::new(ch.pos.x + r, ch.pos.y + h, ch.pos.z + r),
        );
        if cur.intersects(b) {
            if !stepped_this_tick && ch.grounded && b.max.y - ch.pos.y <= params.step_height && b.max.y - ch.pos.y > 0.0 {
                let raised = b.max.y;
                if can_stand_at(Vec3::new(ch.pos.x, raised, ch.pos.z), r, h, graph, grid) {
                    ch.pos.y = raised;
                    stepped_this_tick = true;
                    continue;
                }
            }
            let ox_l = cur.max.x - b.min.x;
            let ox_r = b.max.x - cur.min.x;
            if ox_l <= ox_r {
                ch.pos.x = b.min.x - r - 0.001;
                if b.size().y >= 0.9 { wall_hit += Vec3::new(-1.0, 0.0, 0.0); }
            } else {
                ch.pos.x = b.max.x + r + 0.001;
                if b.size().y >= 0.9 { wall_hit += Vec3::new(1.0, 0.0, 0.0); }
            }
            ch.vel.x = 0.0;
        }
    }

    // Z axis
    ch.pos.z += ch.vel.z * dt;
    let box_z = Aabb::new(
        Vec3::new(ch.pos.x - r, ch.pos.y + 0.04, ch.pos.z - r),
        Vec3::new(ch.pos.x + r, ch.pos.y + h, ch.pos.z + r),
    );
    grid.query_aabb(box_z.expand(Vec3::splat(0.15)), &mut candidates);
    for &si in &candidates {
        let node = &graph.nodes[si as usize];
        if node.collapsed { continue; }
        let b = node.bounds;
        let cur = Aabb::new(
            Vec3::new(ch.pos.x - r, ch.pos.y + 0.04, ch.pos.z - r),
            Vec3::new(ch.pos.x + r, ch.pos.y + h, ch.pos.z + r),
        );
        if cur.intersects(b) {
            if !stepped_this_tick && ch.grounded && b.max.y - ch.pos.y <= params.step_height && b.max.y - ch.pos.y > 0.0 {
                let raised = b.max.y;
                if can_stand_at(Vec3::new(ch.pos.x, raised, ch.pos.z), r, h, graph, grid) {
                    ch.pos.y = raised;
                    stepped_this_tick = true;
                    continue;
                }
            }
            let oz_n = cur.max.z - b.min.z;
            let oz_f = b.max.z - cur.min.z;
            if oz_n <= oz_f {
                ch.pos.z = b.min.z - r - 0.001;
                if b.size().y >= 0.9 { wall_hit += Vec3::new(0.0, 0.0, -1.0); }
            } else {
                ch.pos.z = b.max.z + r + 0.001;
                if b.size().y >= 0.9 { wall_hit += Vec3::new(0.0, 0.0, 1.0); }
            }
            ch.vel.z = 0.0;
        }
    }

    if wall_hit.length_sq() > 0.25 && !ch.grounded {
        ch.wall_normal = wall_hit.normalized();
        ch.wall_contact_timer = 0.16;
    }

    // Y axis (prevents floor tunneling at high fall speed AND upward-velocity floor-snap!)
    let prev_head = prev_y + h;
    ch.pos.y += ch.vel.y * dt;
    ch.grounded = false;
    let sweep_lo = ch.pos.y.min(prev_y);
    let sweep_hi = (ch.pos.y + h).max(prev_head);
    let query_y = Aabb::new(
        Vec3::new(ch.pos.x - r + 0.02, sweep_lo - 0.05, ch.pos.z - r + 0.02),
        Vec3::new(ch.pos.x + r - 0.02, sweep_hi + 0.05, ch.pos.z + r - 0.02),
    );
    grid.query_aabb(query_y, &mut candidates);
    for &si in &candidates {
        let node = &graph.nodes[si as usize];
        if node.collapsed { continue; }
        let b = node.bounds;
        let cur = Aabb::new(
            Vec3::new(ch.pos.x - r + 0.02, ch.pos.y, ch.pos.z - r + 0.02),
            Vec3::new(ch.pos.x + r - 0.02, ch.pos.y + h, ch.pos.z + r - 0.02),
        );
        if cur.intersects(b) {
            let oy_t = b.max.y - cur.min.y;
            let oy_b = cur.max.y - b.min.y;
            if ch.vel.y <= 0.0 && (prev_y >= b.max.y - 0.65 || oy_t <= oy_b) {
                ch.pos.y = b.max.y;
                ch.vel.y = 0.0;
                ch.grounded = true;
            } else if ch.vel.y > 0.0 && prev_head <= b.min.y + 0.45 {
                ch.pos.y = b.min.y - h - 0.001;
                ch.vel.y = 0.0;
            }
        }
    }

    if ch.grounded && ch.slamming {
        ch.slamming = false;
        ch.slam_just_landed = (ch.slam_start_y - ch.pos.y).max(1.2);
        ch.slam_timer = 0.0;
        ch.slide_cd = 0.25;
    }
}

fn can_stand_at(pos: Vec3, r: f32, h: f32, graph: &StructuralGraph, grid: &SpatialGrid) -> bool {
    let box_t = Aabb::new(
        Vec3::new(pos.x - r + 0.02, pos.y + 0.04, pos.z - r + 0.02),
        Vec3::new(pos.x + r - 0.02, pos.y + h, pos.z + r - 0.02),
    );
    let mut fresh = Vec::with_capacity(16);
    grid.query_aabb(box_t, &mut fresh);
    for si in fresh {
        let node = &graph.nodes[si as usize];
        if !node.collapsed && box_t.intersects(node.bounds) {
            return false;
        }
    }
    true
}

fn accel(vel: &mut Vec3, wish_dir: Vec3, wish_speed: f32, acc: f32, dt: f32) {
    let cur = vel.x * wish_dir.x + vel.z * wish_dir.z;
    let add = wish_speed - cur;
    if add <= 0.0 {
        return;
    }
    let gain = (acc * dt).min(add);
    vel.x += wish_dir.x * gain;
    vel.z += wish_dir.z * gain;
}
