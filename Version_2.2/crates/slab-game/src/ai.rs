use std::f32::consts::PI;

use slab_math::{clamp, damp, Aabb, Ray, Vec3};
use slab_physics::{raycast_slabs, SlabId, SlabRole, SpatialGrid, StructuralGraph};

use crate::state::{
    AiMode, Barrel, Enemy, EnemyKind, MoltenCylinder, Projectile, ProjectileStyle,
};

/// Escalating tactical intelligence parameters per Floor Depth (Tier 1..=5).
/// Every level unlocks sharper ballistic prediction, richer attack bursts,
/// faster hazard evasion, cover usage, and tighter squad pincer coordination.
#[derive(Copy, Clone, Debug)]
pub struct AiProfile {
    pub tier: u32,                // 1..=5
    pub lead_accuracy: f32,       // 0.30 (Floor 1) -> 0.98 (Floor 5)
    pub track_air_gravity: bool,  // Floor 3+ solves parabolic arc on airborne targets
    pub move_speed_mult: f32,     // 1.00 -> 1.28
    pub proj_speed_mult: f32,     // 1.00 -> 1.36
    pub fire_cd_mult: f32,        // 1.00 -> 0.66
    pub burst_count: u8,          // Stalker 1..=4, Drone 1..=3, Monolith 3..=5
    pub spread_deg: f32,          // Spread/fan angle for multi-bolt volleys
    pub dodge_enabled: bool,      // Reactive anti-aim & anti-parry jink
    pub dodge_cd: f32,            // 3.2s -> 1.15s
    pub dodge_impulse: f32,       // Lateral boost strength
    pub cover_affinity: f32,      // 0.12 -> 0.88
    pub hazard_radius: f32,       // 5.5m -> 10.5m
    pub pillar_awareness: f32,    // Integrity threshold below which enemies evacuate under overhangs
    pub exploit_reload: bool,     // Floor 3+ squad pushes when player reloads
    pub flank_spread_rad: f32,    // Angular encirclement spread around player
    // Distinct combat-distance roles (prevents spawn-to-spawn parry spam!)
    pub max_fire_range: f32,      // Stalker: mid-close (17.5..21.5m), Drone: mid-long (34..42m)
    pub ideal_range: f32,         // Stalker: ~11.5m, Drone: ~25.5m, Monolith: ~17.5m
    pub min_preferred_range: f32, // Drone retreats if player rushes < 15.5m
    pub melee_kick_range: f32,    // Stalker/Monolith close-range hydraulic kick reach!
}

impl AiProfile {
    /// Supports Tiers `1..=6` where Tier `6` is **APEX** (used for Daily Seed, Duel vs Mimic, and Floor 7–8!).
    pub fn for_floor(floor_depth: u32, kind: EnemyKind) -> Self {
        let tier = if kind == EnemyKind::Mimic {
            6
        } else {
            floor_depth.clamp(1, 6)
        };
        let is_apex = tier >= 6;
        let t = ((tier - 1) as f32 / 4.0).min(1.0); // 0.0 on Tier 1 -> 1.0 on Tier 5..6
        let apex_bonus = if is_apex { 1.0 } else { 0.0 };

        let burst_count = match kind {
            EnemyKind::Stalker => match tier {
                1 => 1,
                2 | 3 => 2,
                _ => 3, // Nerfed from 4+twin-bracket spam to crisp 3-shot rotary burst
            },
            EnemyKind::Drone => match tier {
                1..=3 => 1,
                4 | 5 => 2,
                _ => 3,
            },
            EnemyKind::Monolith => match tier {
                1 | 2 => 2,
                3..=5 => 3,
                _ => 4,
            },
            EnemyKind::Mimic => 3,
        };

        let (max_fire_range, ideal_range, min_preferred_range, melee_kick_range) = match kind {
            EnemyKind::Stalker => (17.0 + t * 3.5 + apex_bonus * 2.0, 11.2, 4.5, 3.6),
            EnemyKind::Drone => (32.0 + t * 6.0 + apex_bonus * 4.0, 24.5, 15.0, 0.0),
            EnemyKind::Monolith => (23.0 + t * 3.5 + apex_bonus * 2.5, 17.0, 9.5, 4.0),
            EnemyKind::Mimic => (42.0, 14.5, 7.2, 0.0),
        };

        Self {
            tier,
            // Capped human-dodgeable ballistic lead (0.18 -> 0.54, max 0.60 at APEX — no unfair aimbot!)
            lead_accuracy: (0.18 + t * 0.36 + apex_bonus * 0.06).min(0.62),
            track_air_gravity: tier >= 4,
            move_speed_mult: 1.00 + t * 0.16 + apex_bonus * 0.06,
            proj_speed_mult: 1.00 + t * 0.14 + apex_bonus * 0.04,
            fire_cd_mult: (1.00 - t * 0.24 - apex_bonus * 0.04).max(0.72),
            burst_count,
            spread_deg: match kind {
                EnemyKind::Drone => 6.8 + (tier.min(5) as f32) * 1.0,
                EnemyKind::Monolith => 8.2,
                EnemyKind::Stalker => 4.2,
                EnemyKind::Mimic => 2.8,
            },
            dodge_enabled: tier >= 2,
            dodge_cd: (3.4 - t * 1.45 - apex_bonus * 0.20).max(1.55),
            dodge_impulse: 5.8 + t * 3.2 + apex_bonus * 1.2,
            cover_affinity: (0.12 + t * 0.64 + apex_bonus * 0.06).min(0.84),
            hazard_radius: 5.5 + t * 4.2 + apex_bonus * 1.2,
            pillar_awareness: if tier == 1 { 0.30 } else { (0.45 + t * 0.28 + apex_bonus * 0.06).min(0.80) },
            exploit_reload: tier >= 3,
            flank_spread_rad: 0.65 + t * 0.68 + apex_bonus * 0.16,
            max_fire_range,
            ideal_range,
            min_preferred_range,
            melee_kick_range,
        }
    }
}

/// Snapshot of battlefield context fed into the Squad AI Director every physics tick.
pub struct AiWorldCtx<'a> {
    pub floor_depth: u32,
    pub daily_nerf: bool,
    pub arena_radius: f32,
    pub player_pos: Vec3,
    pub player_eye: Vec3,
    pub player_vel: Vec3,
    pub player_fwd: Vec3,
    pub player_grounded: bool,
    pub player_sliding: bool,
    pub player_reloading: bool,
    pub player_chambers: u8,
    pub molten: &'a MoltenCylinder,
    pub barrels: &'a [Barrel],
    pub projectiles: &'a [Projectile],
    /// Incoming player fast/melee threats `(pos, vel)` (Ricochet bullets, Thrown Scythe, Boomerangs) for APEX evasion!
    pub player_threats: &'a [(Vec3, Vec3)],
    pub graph: &'a StructuralGraph,
    pub grid: &'a SpatialGrid,
}

/// Action emitted by the AI step for `main.rs` to execute (projectiles, pillar traps, barrel traps, bank-shots, kicks).
pub struct AiStepOutput {
    pub spawned_projectiles: Vec<Projectile>,
    pub pillar_shots: Vec<(Vec3, SlabId, f32)>, // (origin, slab_id, dmg) — Mimic / APEX structural collapse traps!
    pub barrel_shots: Vec<(Vec3, usize)>,       // (origin, barrel_idx) — APEX enemies shoot barrels near player!
    pub mimic_bank_shots: Vec<(Vec3, Vec3)>,    // (origin, dir) — APEX Mimic wall-ricochet bank shots around cover!
    pub muzzle_flashes: Vec<(Vec3, ProjectileStyle)>,
    pub melee_kicks: Vec<(usize, Vec3, f32)>,   // (enemy_idx, kick_world_pos, dmg) — Stalker/Monolith close kick!
    pub kick_windups: Vec<Vec3>,                // Telegraph audio/spark cue when Stalker cocks leg for kick
}

/// Human-like ballistic intercept solver with realistic angular tracking cap:
/// Fast parkour movement (sliding, wall-kicking, dashing, recoil-jumping > 8 m/s) naturally outruns
/// enemy lead tracking so speed is always rewarded even against high-tier enemies!
pub fn compute_lead_aim(
    origin: Vec3,
    target_pos: Vec3,
    target_vel: Vec3,
    target_grounded: bool,
    proj_speed: f32,
    lead_accuracy: f32,
    track_air_gravity: bool,
) -> Vec3 {
    let sp = proj_speed.max(4.0);
    let to_t = target_pos - origin;
    let dist = to_t.length().max(0.1);
    let to_dir = to_t * (1.0 / dist);

    // 1. Speed-based angular tracking degradation: fast tangential motion degrades enemy lock!
    let v_along = to_dir * target_vel.dot(to_dir);
    let v_perp = target_vel - v_along;
    let tang_spd = v_perp.length();
    let speed_penalty = if tang_spd > 4.2 {
        1.0 / (1.0 + (tang_spd - 4.2) * 0.24)
    } else {
        1.0
    };
    let eff_lead = (lead_accuracy * speed_penalty).clamp(0.0, 0.62);

    // 2. Cap tracked velocity magnitude at 7.2 m/s so high-speed parkour/dashes genuinely evade shots!
    let v_len = target_vel.length();
    let tracked_vel = if v_len > 7.2 {
        target_vel * (7.2 / v_len)
    } else {
        target_vel
    };

    let mut t = (dist / sp).min(1.25);
    let mut pred = target_pos;
    for _ in 0..2 {
        let mut dp = tracked_vel * (t * eff_lead);
        if track_air_gravity && !target_grounded {
            // Softened gravity compensation so jumping/air-strafing still throws off shots!
            dp.y -= 0.5 * 19.5 * t * t * eff_lead * 0.22;
        }
        pred = target_pos + dp;
        if pred.y < 0.85 {
            pred.y = 0.85;
        }
        t = (origin.distance(pred) / sp).min(1.25);
    }
    (pred - origin).normalize_or(Vec3::new(0.0, 0.0, -1.0))
}

/// Checks if a Drone bounding box `(radius=0.85, half_y=0.62)` overlaps ANY non-collapsed slab (walls, ceilings, catwalks!).
fn is_drone_blocked(pos: Vec3, arena_radius: f32, graph: &StructuralGraph, grid: &SpatialGrid) -> bool {
    let lim = arena_radius - 1.6;
    if pos.x.abs() > lim || pos.z.abs() > lim || pos.y < 1.8 || pos.y > 16.5 {
        return true;
    }
    let r = 0.85;
    let hy = 0.62;
    let query = Aabb::new(
        Vec3::new(pos.x - r, pos.y - hy, pos.z - r),
        Vec3::new(pos.x + r, pos.y + hy, pos.z + r),
    );
    let mut cands = Vec::with_capacity(8);
    grid.query_aabb(query, &mut cands);
    for si in cands {
        let n = &graph.nodes[si as usize];
        if !n.collapsed && query.intersects(n.bounds) {
            return true;
        }
    }
    false
}

/// True 3D obstacle steering for Drones: probes horizontal & vertical rays through `SpatialGrid`
/// so Drones smoothly navigate AROUND walls, pillars, bridges, and ceilings instead of clipping!
fn steer_drone_3d(
    pos: Vec3,
    desired_dir: Vec3,
    arena_radius: f32,
    graph: &StructuralGraph,
    grid: &SpatialGrid,
) -> Vec3 {
    let base = desired_dir.normalize_or(Vec3::Z);
    let base_xz = Vec3::new(base.x, 0.0, base.z).normalize_or(Vec3::Z);
    let probe_dist = 3.4;

    let candidates: [Vec3; 9] = [
        base,
        rot_yaw(base_xz, 0.48),
        rot_yaw(base_xz, -0.48),
        rot_yaw(base_xz, 1.05),
        rot_yaw(base_xz, -1.05),
        rot_yaw(base_xz, 1.75),
        rot_yaw(base_xz, -1.75),
        (base_xz * 0.65 + Vec3::new(0.0, 0.76, 0.0)).normalized(),
        (base_xz * 0.65 + Vec3::new(0.0, -0.76, 0.0)).normalized(),
    ];

    let mut best_dir = base;
    let mut best_score = -999.0f32;
    for cand in candidates {
        let mut score = cand.dot(base) * 2.4;
        if let Some(hit) = raycast_slabs(graph, grid, Ray::new(pos, cand), probe_dist) {
            // Closer wall -> much stronger penalty!
            score -= (1.0 - (hit.t / probe_dist).clamp(0.0, 1.0)) * 8.5 + 1.5;
        }
        let p_mid = pos + cand * 1.45;
        let p_far = pos + cand * probe_dist;
        if is_drone_blocked(p_mid, arena_radius, graph, grid) {
            score -= 7.5;
        } else if is_drone_blocked(p_far, arena_radius, graph, grid) {
            score -= 2.8;
        }
        if score > best_score {
            best_score = score;
            best_dir = cand;
        }
    }
    best_dir
}

/// Watertight 3D solid collision resolver for Drones:
/// 1) Swept raycast prevents tunneling through thin walls/ceilings at high bank/dodge speed;
/// 2) 2-pass 3-axis (X, Y, Z) minimum-penetration depenetration against ALL non-collapsed slabs (regardless of thickness!).
fn resolve_drone_3d_collision(
    prev_pos: Vec3,
    pos: &mut Vec3,
    vel: &mut Vec3,
    arena_radius: f32,
    graph: &StructuralGraph,
    grid: &SpatialGrid,
) {
    let r = 0.85f32;
    let hy = 0.62f32;

    // 1. Swept raycast from prev_pos to *pos prevents phasing through thin walls/ceilings!
    let delta = *pos - prev_pos;
    let dlen = delta.length();
    if dlen > 1e-4 {
        let dir = delta * (1.0 / dlen);
        let pad = r.min(hy);
        if let Some(hit) = raycast_slabs(graph, grid, Ray::new(prev_pos, dir), dlen + pad) {
            let n = if hit.normal.length_sq() > 0.25 { hit.normal.normalized() } else { -dir };
            let safe_t = (hit.t - pad - 0.04).max(0.0);
            *pos = prev_pos + dir * safe_t + n * 0.02;
            let vn = vel.dot(n);
            if vn < 0.0 {
                *vel -= n * vn;
            }
        }
    }

    // 2. Clamp outer arena walls & vertical bounds
    let lim = arena_radius - 1.6;
    if pos.x < -lim { pos.x = -lim; vel.x = vel.x.max(0.0); }
    if pos.x > lim { pos.x = lim; vel.x = vel.x.min(0.0); }
    if pos.z < -lim { pos.z = -lim; vel.z = vel.z.max(0.0); }
    if pos.z > lim { pos.z = lim; vel.z = vel.z.min(0.0); }
    if pos.y < 2.2 { pos.y = 2.2; vel.y = vel.y.max(0.0); }
    if pos.y > 15.5 { pos.y = 15.5; vel.y = vel.y.min(0.0); }

    // 3. Two-pass 3D AABB minimum-overlap resolution against EVERY non-collapsed slab (walls + ceilings + bridges!)
    let mut ecands = Vec::with_capacity(12);
    for _ in 0..2 {
        let query_eb = Aabb::new(
            Vec3::new(pos.x - r, pos.y - hy, pos.z - r),
            Vec3::new(pos.x + r, pos.y + hy, pos.z + r),
        );
        grid.query_aabb(query_eb, &mut ecands);
        for &si in &ecands {
            let n = &graph.nodes[si as usize];
            if n.collapsed { continue; }
            let b = n.bounds;
            let eb = Aabb::new(
                Vec3::new(pos.x - r, pos.y - hy, pos.z - r),
                Vec3::new(pos.x + r, pos.y + hy, pos.z + r),
            );
            if !eb.intersects(b) {
                continue;
            }
            let ox_l = eb.max.x - b.min.x;
            let ox_r = b.max.x - eb.min.x;
            let oy_b = eb.max.y - b.min.y;
            let oy_t = b.max.y - eb.min.y;
            let oz_n = eb.max.z - b.min.z;
            let oz_f = b.max.z - eb.min.z;

            let min_x = ox_l.min(ox_r);
            let min_y = oy_b.min(oy_t);
            let min_z = oz_n.min(oz_f);

            if min_y <= min_x && min_y <= min_z {
                if oy_t < oy_b {
                    pos.y = b.max.y + hy + 0.01;
                    vel.y = vel.y.max(0.0);
                } else {
                    pos.y = b.min.y - hy - 0.01;
                    vel.y = vel.y.min(0.0);
                }
            } else if min_x <= min_z {
                if ox_l < ox_r {
                    pos.x = b.min.x - r - 0.01;
                    vel.x = vel.x.min(0.0);
                } else {
                    pos.x = b.max.x + r + 0.01;
                    vel.x = vel.x.max(0.0);
                }
            } else if oz_n < oz_f {
                pos.z = b.min.z - r - 0.01;
                vel.z = vel.z.min(0.0);
            } else {
                pos.z = b.max.z + r + 0.01;
                vel.z = vel.z.max(0.0);
            }
        }
    }
}

/// Strict unobstructed line-of-sight test between `from` and `to` using `SpatialGrid` DDA.
/// Uses tight `0.08m` endpoint clearance so thin concrete walls NEVER let enemies see or shoot through them!
fn has_unobstructed_line(from: Vec3, to: Vec3, graph: &StructuralGraph, grid: &SpatialGrid) -> bool {
    let delta = to - from;
    let dist = delta.length();
    if dist <= 0.12 {
        return true;
    }
    let dir = delta * (1.0 / dist);
    raycast_slabs(graph, grid, Ray::new(from, dir), (dist - 0.08).max(0.04)).is_none()
}

/// Rotates a direction horizontally around `+Y` by `angle_rad`.
fn rot_yaw(dir: Vec3, angle_rad: f32) -> Vec3 {
    let (s, c) = angle_rad.sin_cos();
    Vec3::new(dir.x * c + dir.z * s, dir.y, -dir.x * s + dir.z * c).normalized()
}

/// Checks whether a horizontal position lies inside a solid vertical pillar/wall or the central elevator shaft.
fn is_xz_blocked(pos: Vec3, radius: f32, arena_radius: f32, graph: &StructuralGraph, grid: &SpatialGrid) -> bool {
    let lim = arena_radius - 1.5;
    if pos.x.abs() > lim || pos.z.abs() > lim {
        return true;
    }
    if pos.x.abs() < 3.7 && pos.z.abs() < 3.7 {
        return true;
    }
    let query = Aabb::new(
        Vec3::new(pos.x - radius, pos.y + 0.15, pos.z - radius),
        Vec3::new(pos.x + radius, pos.y + 1.65, pos.z + radius),
    );
    let mut cands = Vec::with_capacity(8);
    grid.query_aabb(query, &mut cands);
    for si in cands {
        let n = &graph.nodes[si as usize];
        if !n.collapsed && n.bounds.size().y >= 0.85 && query.intersects(n.bounds) {
            return true;
        }
    }
    false
}

/// Multi-ray feeler steering: smoothly steers around pillars, walls, and the central elevator pit.
fn steer_around_obstacles(
    pos: Vec3,
    desired_dir: Vec3,
    radius: f32,
    tier: u32,
    arena_radius: f32,
    graph: &StructuralGraph,
    grid: &SpatialGrid,
) -> Vec3 {
    let base = Vec3::new(desired_dir.x, 0.0, desired_dir.z).normalize_or(Vec3::Z);
    let probe_dist = 2.6 + (tier as f32) * 0.25;
    let angles_5: [f32; 5] = [0.0, 0.45, -0.45, 0.95, -0.95];
    let angles_7: [f32; 7] = [0.0, 0.35, -0.35, 0.78, -0.78, 1.28, -1.28];
    let candidates: &[f32] = if tier >= 3 { &angles_7 } else { &angles_5 };

    let mut best_dir = base;
    let mut best_score = -999.0f32;

    for &ang in candidates {
        let cand = rot_yaw(base, ang);
        let p_near = pos + cand * (probe_dist * 0.48);
        let p_far = pos + cand * probe_dist;
        let blk_near = is_xz_blocked(p_near, radius, arena_radius, graph, grid);
        let blk_far = is_xz_blocked(p_far, radius, arena_radius, graph, grid);

        let mut score = cand.dot(base) * 2.2;
        if blk_near {
            score -= 6.0;
        } else if blk_far {
            score -= 2.2;
        }
        // Penalize heading straight toward central shaft abyss
        if p_far.xz().length() < 4.5 {
            score -= 3.2;
        }
        if score > best_score {
            best_score = score;
            best_dir = cand;
        }
    }
    best_dir
}

/// Evaluates nearby concrete pillars/walls to find a valid tactical cover position shielded from the player.
fn find_best_cover(
    enemy_pos: Vec3,
    player_pos: Vec3,
    enemy_radius: f32,
    arena_radius: f32,
    graph: &StructuralGraph,
    grid: &SpatialGrid,
    molten: &MoltenCylinder,
) -> Option<Vec3> {
    let mut best: Option<(Vec3, f32)> = None;
    for node in &graph.nodes {
        if node.collapsed {
            continue;
        }
        // Only use intact walls / sturdy pillars (avoid cracked weak pillars about to collapse!)
        if matches!(node.role, SlabRole::Foundation | SlabRole::Ceiling | SlabRole::Catwalk | SlabRole::OuterWall) {
            continue;
        }
        if node.role == SlabRole::WeakPillar && node.integrity < 0.65 {
            continue;
        }
        let sz = node.bounds.size();
        if sz.y < 1.35 || node.bounds.min.y > 0.6 {
            continue;
        }
        let center = node.bounds.center();
        let d_enemy = center.xz().length_sq();
        let _ = d_enemy;
        let dist_from_enemy = Vec3::new(center.x - enemy_pos.x, 0.0, center.z - enemy_pos.z).length();
        if dist_from_enemy > 13.5 || dist_from_enemy < 1.4 {
            continue;
        }
        let from_player = Vec3::new(center.x - player_pos.x, 0.0, center.z - player_pos.z);
        let dist_player = from_player.length();
        if dist_player < 5.0 || dist_player > 24.0 {
            continue;
        }
        let away = from_player * (1.0 / dist_player);
        let half_r = sz.x.max(sz.z) * 0.5 + enemy_radius + 0.65;
        let cand = Vec3::new(center.x + away.x * half_r, 0.05, center.z + away.z * half_r);
        if is_xz_blocked(cand, enemy_radius, arena_radius, graph, grid) {
            continue;
        }
        if molten.active && cand.distance(molten.pos) < 8.0 {
            continue;
        }
        // Verify line-of-sight from player eye to cover crouch/stand point is actually broken by this obstacle
        let cover_chest = cand + Vec3::new(0.0, 1.25, 0.0);
        let p_eye = player_pos + Vec3::new(0.0, 1.5, 0.0);
        let to_c = cover_chest - p_eye;
        let d_c = to_c.length().max(0.1);
        if raycast_slabs(graph, grid, Ray::new(p_eye, to_c * (1.0 / d_c)), d_c - 0.15).is_none() {
            continue;
        }
        // Score prefers close cover at ideal combat distance (10..18m)
        let ideal_dist_pen = (dist_player - 13.0).abs() * 0.35;
        let score = 15.0 - dist_from_enemy * 0.85 - ideal_dist_pen;
        if best.map_or(true, |(_, bs)| score > bs) {
            best = Some((cand, score));
        }
    }
    best.map(|(p, _)| p)
}

/// Evaluates immediate spatial hazards (Molten Cylinder, damaged overhanging pillars, explosive barrels,
/// and incoming parried cyan bolts) and returns a weighted evacuation vector if endangered.
fn compute_hazard_escape(
    en: &Enemy,
    prof: &AiProfile,
    ctx: &AiWorldCtx<'_>,
) -> Option<Vec3> {
    let mut escape = Vec3::ZERO;
    let ec = if en.kind == EnemyKind::Drone {
        en.pos
    } else {
        en.pos + Vec3::new(0.0, 1.0, 0.0)
    };

    // 1. Active Molten Cylinder grenade avoidance
    if ctx.molten.active {
        let to_me = ec - ctx.molten.pos;
        let d = to_me.length();
        if d < prof.hazard_radius {
            let weight = (1.0 - d / prof.hazard_radius) * 3.5;
            let horiz = Vec3::new(to_me.x, 0.0, to_me.z).normalize_or(Vec3::X);
            escape += horiz * weight;
            if en.kind == EnemyKind::Drone {
                escape.y += 1.6 * weight;
            }
        }
    }

    // 2. Weakened pillar / impending ceiling slab collapse avoidance!
    if en.kind != EnemyKind::Drone {
        for node in &ctx.graph.nodes {
            if node.collapsed {
                continue;
            }
            if node.role == SlabRole::WeakPillar && node.integrity < prof.pillar_awareness {
                let c = node.bounds.center();
                let delta = Vec3::new(en.pos.x - c.x, 0.0, en.pos.z - c.z);
                let d = delta.length();
                if d < 5.2 {
                    let urgency = (1.0 - node.integrity) * (1.0 - d / 5.2) * 3.2;
                    escape += delta.normalize_or(Vec3::X) * urgency;
                }
            }
        }
    }

    // 3. Explosive barrel distancing when player is aiming near that barrel (Tier 3+)
    if prof.tier >= 3 {
        for br in ctx.barrels {
            if !br.alive {
                continue;
            }
            let d = ec.distance(br.pos);
            if d < 4.6 {
                let p_to_b = (br.pos - ctx.player_eye).normalized();
                if p_to_b.dot(ctx.player_fwd) > 0.82 || d < 2.6 {
                    let away = Vec3::new(ec.x - br.pos.x, 0.0, ec.z - br.pos.z).normalize_or(Vec3::Z);
                    escape += away * 2.0;
                }
            }
        }
    }

    // 4. Incoming parried cyan projectile jink-evasion (Tier 3+)
    if prof.tier >= 3 {
        for p in ctx.projectiles {
            if !p.from_player {
                continue;
            }
            let to_me = ec - p.pos;
            let d = to_me.length();
            if d < 14.0 && d > 0.3 {
                let pdir = p.vel.normalized();
                if pdir.dot(to_me * (1.0 / d)) > 0.88 {
                    // Dodge perpendicular to projectile velocity!
                    let perp = Vec3::new(-pdir.z, 0.0, pdir.x).normalize_or(Vec3::X) * en.flank_sign;
                    escape += perp * 3.8;
                    if en.kind == EnemyKind::Drone {
                        escape.y += 1.4;
                    }
                }
            }
        }
    }

    // 5. High-IQ Weapon Threat Evasion (Tier 4+ & APEX): sidesteps incoming thrown Scythes, Boomerangs & Ricochet slugs!
    if prof.tier >= 4 {
        let sense_dist = if prof.tier >= 6 { 17.0 } else { 12.0 };
        for &(tpos, tvel) in ctx.player_threats {
            let speed_sq = tvel.length_sq();
            if speed_sq < 4.0 {
                continue;
            }
            let to_me = ec - tpos;
            let d = to_me.length();
            if d < sense_dist && d > 0.25 {
                let tdir = tvel * (1.0 / speed_sq.sqrt());
                if tdir.dot(to_me * (1.0 / d)) > 0.84 {
                    let perp = Vec3::new(-tdir.z, 0.0, tdir.x).normalize_or(Vec3::X) * en.flank_sign;
                    escape += perp * if prof.tier >= 6 { 4.4 } else { 3.2 };
                    if en.kind == EnemyKind::Drone {
                        escape.y += 1.8;
                    }
                }
            }
        }
    }

    if escape.length_sq() > 0.09 {
        Some(escape.normalized())
    } else {
        None
    }
}

/// Checks if an APEX enemy (Tier 6 / Mimic) can shoot an explosive barrel while the player is standing near it!
fn try_barrel_trap(origin: Vec3, ctx: &AiWorldCtx<'_>) -> Option<(usize, Vec3)> {
    for (bi, br) in ctx.barrels.iter().enumerate() {
        if !br.alive {
            continue;
        }
        if br.pos.distance(ctx.player_pos + Vec3::Y) < 5.8 {
            let to_b = br.pos - origin;
            let dist = to_b.length().max(0.1);
            if dist < 34.0 {
                let dir = to_b * (1.0 / dist);
                if raycast_slabs(ctx.graph, ctx.grid, Ray::new(origin, dir), (dist - 0.5).max(0.1)).is_none() {
                    return Some((bi, dir));
                }
            }
        }
    }
    None
}

/// APEX Mimic wall-ricochet bank-shot solver: when the player takes cover behind a concrete slab,
/// probes flanking wall bounce angles using exact specular reflection `r = d - 2(d.n)n` to curve a shot around corners!
fn try_mimic_bank_shot(origin: Vec3, p_target: Vec3, ctx: &AiWorldCtx<'_>) -> Option<Vec3> {
    let to_p = p_target - origin;
    let base_dir = Vec3::new(to_p.x, 0.0, to_p.z).normalize_or(Vec3::Z);
    let probe_angles: [f32; 8] = [0.35, -0.35, 0.65, -0.65, 0.98, -0.98, 1.32, -1.32];
    for &ang in &probe_angles {
        let cand_dir = rot_yaw(base_dir, ang);
        let ray1 = Ray::new(origin, cand_dir);
        if let Some(hit) = raycast_slabs(ctx.graph, ctx.grid, ray1, 24.0) {
            // Only bank off vertical walls/pillars
            if hit.normal.y.abs() > 0.45 {
                continue;
            }
            let n = hit.normal.normalized();
            let refl = (cand_dir - n * (2.0 * cand_dir.dot(n))).normalized();
            let bpt = hit.point + n * 0.08;
            let to_target = p_target - bpt;
            let d2 = to_target.length().max(0.1);
            if d2 > 28.0 {
                continue;
            }
            let dir_to_t = to_target * (1.0 / d2);
            if refl.dot(dir_to_t) > 0.94 {
                if raycast_slabs(ctx.graph, ctx.grid, Ray::new(bpt, refl), (d2 - 0.35).max(0.1)).is_none() {
                    return Some(cand_dir);
                }
            }
        }
    }
    None
}

/// Checks if the Mimic (Tier 6 Duel Boss AI) can drop a WeakPillar ceiling onto the player!
fn try_mimic_pillar_trap(
    origin: Vec3,
    ctx: &AiWorldCtx<'_>,
) -> Option<(SlabId, Vec3)> {
    for node in &ctx.graph.nodes {
        if node.collapsed || node.role != SlabRole::WeakPillar {
            continue;
        }
        let pc = node.bounds.center();
        let p_horiz = Vec3::new(ctx.player_pos.x - pc.x, 0.0, ctx.player_pos.z - pc.z).length();
        // Player standing within ceiling overhang footprint (~4.0m) of an intact weak pillar!
        if p_horiz < 4.1 {
            let aim_pt = Vec3::new(pc.x, 2.2, pc.z);
            let to_pil = aim_pt - origin;
            let dist = to_pil.length().max(0.1);
            if dist < 28.0 {
                if let Some(hit) = raycast_slabs(ctx.graph, ctx.grid, Ray::new(origin, to_pil * (1.0 / dist)), dist + 1.0) {
                    if let slab_physics::HitKind::Slab(sid) = hit.kind {
                        if sid == node.id {
                            return Some((node.id, to_pil * (1.0 / dist)));
                        }
                    }
                }
            }
        }
    }
    None
}

/// Main tactical Squad AI + individual enemy simulation step.
pub fn step_enemies_ai(
    enemies: &mut [Enemy],
    ctx: &AiWorldCtx<'_>,
    dt: f32,
) -> AiStepOutput {
    let mut out = AiStepOutput {
        spawned_projectiles: Vec::new(),
        pillar_shots: Vec::new(),
        barrel_shots: Vec::new(),
        mimic_bank_shots: Vec::new(),
        muzzle_flashes: Vec::new(),
        melee_kicks: Vec::new(),
        kick_windups: Vec::new(),
    };

    let n_enemies = enemies.len();
    if n_enemies == 0 {
        return out;
    }

    // ---------------------------------------------------------------------
    // PHASE 1: SQUAD DIRECTOR — Pincer Sector Assignment & Anti-Clumping
    // ---------------------------------------------------------------------
    let mut alive_indices: Vec<usize> = Vec::with_capacity(n_enemies);
    let mut positions: Vec<Vec3> = Vec::with_capacity(n_enemies);
    for (i, en) in enemies.iter().enumerate() {
        positions.push(en.pos);
        if en.alive {
            alive_indices.push(i);
        }
    }

    // Assign alternating pincer flank slots around the player so squad creates crossfire!
    let mut flank_angles = vec![0.0f32; n_enemies];
    let alive_count = alive_indices.len().max(1);
    for (rank, &idx) in alive_indices.iter().enumerate() {
        let sign = if rank % 2 == 0 { 1.0 } else { -1.0 };
        enemies[idx].flank_sign = sign;
        let ring_idx = (rank / 2) as f32 + 1.0;
        let sector = (ring_idx / ((alive_count as f32 * 0.5).max(1.0))) * PI * 0.72;
        flank_angles[idx] = sign * sector;
    }

    // Global stagger budget so multiple enemies fire in fair readable waves (never 3-way simultaneous spam!)
    let max_simultaneous_starts = if ctx.daily_nerf || ctx.floor_depth <= 3 {
        1
    } else {
        2
    };
    let mut volleys_started_this_tick = 0usize;

    let p_target = ctx.player_pos + Vec3::new(0.0, if ctx.player_sliding { 0.64 } else { 1.12 }, 0.0);

    // ---------------------------------------------------------------------
    // PHASE 2: INDIVIDUAL TACTICAL BRAIN, MOVEMENT & ATTACK EXECUTION
    // ---------------------------------------------------------------------
    for i in 0..n_enemies {
        if !enemies[i].alive {
            continue;
        }
        let prof = AiProfile::for_floor(ctx.floor_depth, enemies[i].kind);

        // Decay timers & bespoke v2.0 animation pulses
        enemies[i].flash = (enemies[i].flash - dt * 5.0).max(0.0);
        enemies[i].flinch_t = (enemies[i].flinch_t - dt * 4.2).max(0.0);
        enemies[i].fire_recoil = (enemies[i].fire_recoil - dt * 6.5).max(0.0);
        enemies[i].dodge_cd = (enemies[i].dodge_cd - dt).max(0.0);
        enemies[i].dodge_timer = (enemies[i].dodge_timer - dt).max(0.0);
        enemies[i].mode_timer = (enemies[i].mode_timer - dt).max(0.0);
        enemies[i].kick_cd = (enemies[i].kick_cd - dt).max(0.0);
        enemies[i].stun_timer = (enemies[i].stun_timer - dt).max(0.0);
        enemies[i].parry_t = (enemies[i].parry_t - dt * 3.0).max(0.0);
        enemies[i].mimic_parry_cd = (enemies[i].mimic_parry_cd - dt).max(0.0);
        enemies[i].mimic_bank_cd = (enemies[i].mimic_bank_cd - dt).max(0.0);
        enemies[i].jump_cd = (enemies[i].jump_cd - dt).max(0.0);
        if enemies[i].reload_t > 0.0 {
            enemies[i].reload_t = (enemies[i].reload_t - dt).max(0.0);
        }

        let kind = enemies[i].kind;
        let origin = match kind {
            EnemyKind::Drone => enemies[i].pos,
            EnemyKind::Monolith => enemies[i].pos + Vec3::new(0.0, 1.75, 0.0),
            _ => enemies[i].pos + Vec3::new(0.0, 1.38, 0.0),
        };

        let to_p = p_target - origin;
        let dist = to_p.length().max(0.1);
        let horiz_dist = Vec3::new(to_p.x, 0.0, to_p.z).length();
        let dir_to_p = to_p * (1.0 / dist);
        let dir_xz = Vec3::new(to_p.x, 0.0, to_p.z).normalize_or(Vec3::Z);
        let side = Vec3::new(-dir_xz.z, 0.0, dir_xz.x);

        // Strict unobstructed sightline test (accounts for sliding height & thin walls — zero wallhacks!)
        let sight_range = (prof.max_fire_range + 8.0).max(40.0);
        let has_los = dist < sight_range
            && (has_unobstructed_line(origin, p_target, ctx.graph, ctx.grid)
                || has_unobstructed_line(origin, ctx.player_eye, ctx.graph, ctx.grid));
        if has_los {
            enemies[i].last_seen_player = ctx.player_pos;
            enemies[i].los_lost_time = 0.0;
        } else {
            enemies[i].los_lost_time += dt;
        }

        // Aiming orientation (tracks player smoothly even around corners via last_seen_player)
        let look_target = if has_los {
            p_target
        } else {
            enemies[i].last_seen_player + Vec3::new(0.0, 1.1, 0.0)
        };
        let to_look = look_target - origin;
        let look_xz = Vec3::new(to_look.x, 0.0, to_look.z).normalize_or(dir_xz);
        let target_yaw = (-look_xz.x).atan2(-look_xz.z);
        // Smooth shortest-angle yaw tracking (snappier on higher floors)
        let mut dyaw = (target_yaw - enemies[i].yaw) % std::f32::consts::TAU;
        if dyaw > PI { dyaw -= std::f32::consts::TAU; }
        if dyaw < -PI { dyaw += std::f32::consts::TAU; }
        let turn_rate = 6.5 + prof.tier as f32 * 2.2;
        enemies[i].yaw += dyaw * (1.0 - (-turn_rate * dt).exp());

        let horiz_d = Vec3::new(to_look.x, 0.0, to_look.z).length().max(0.1);
        let target_pitch = to_look.y.atan2(horiz_d).clamp(-0.72, 0.72);
        enemies[i].aim_pitch = damp(enemies[i].aim_pitch, target_pitch, 10.0, dt);

        // Close-range Melee Kick state machine for Stalker & Monolith (prevents point-blank bullet spam!)
        if enemies[i].stun_timer > 0.0 {
            enemies[i].kick_windup = 0.0;
            enemies[i].kick_active = 0.0;
            enemies[i].charge_t = 0.0;
            enemies[i].burst_left = 0;
        } else if prof.melee_kick_range > 0.1 {
            if enemies[i].kick_windup > 0.0 {
                enemies[i].kick_windup = (enemies[i].kick_windup - dt).max(0.0);
                enemies[i].charge_t = 0.85;
                if enemies[i].kick_windup <= 0.0 {
                    enemies[i].kick_active = 0.24;
                    enemies[i].kick_hit_done = false;
                }
            } else if enemies[i].kick_active > 0.0 {
                enemies[i].kick_active = (enemies[i].kick_active - dt).max(0.0);
                if enemies[i].kick_active <= 0.17 && !enemies[i].kick_hit_done {
                    enemies[i].kick_hit_done = true;
                    let kick_dmg = if kind == EnemyKind::Monolith { 22.0 } else { 15.0 + (prof.tier as f32) * 1.4 };
                    let kick_pt = enemies[i].pos + Vec3::new(0.0, 0.85, 0.0) + dir_xz * 1.1;
                    out.melee_kicks.push((i, kick_pt, kick_dmg));
                }
            } else if horiz_dist <= prof.melee_kick_range
                && (ctx.player_pos.y - enemies[i].pos.y).abs() < 2.1
                && enemies[i].kick_cd <= 0.0
                && has_los
            {
                enemies[i].kick_windup = 0.34;
                enemies[i].kick_cd = 1.65;
                enemies[i].burst_left = 0;
                enemies[i].fire_cd = enemies[i].fire_cd.max(0.95);
                out.kick_windups.push(enemies[i].pos + Vec3::new(0.0, 0.75, 0.0));
            }
        }

        // Detect if player crosshair is locked directly onto this enemy!
        let p_to_e = (origin - ctx.player_eye).normalized();
        let player_aim_dot = p_to_e.dot(ctx.player_fwd);
        let under_crosshair = has_los && player_aim_dot > (0.975 - prof.tier as f32 * 0.006) && dist < 28.0;

        // Reactive anti-aim lateral dodge burst on Tier 2+!
        if prof.dodge_enabled && under_crosshair && enemies[i].dodge_cd <= 0.0 && kind != EnemyKind::Monolith {
            let jink_sign = if enemies[i].strafe_phase.sin() >= 0.0 { 1.0 } else { -1.0 } * enemies[i].flank_sign;
            let mut dv = side * (jink_sign * prof.dodge_impulse);
            if kind == EnemyKind::Drone {
                // Seraphic Drone combines crisp lateral bank + sudden vertical altitude snap!
                dv.y = if enemies[i].pos.y > 5.0 { -3.8 } else { 4.2 };
                enemies[i].preferred_alt = clamp(enemies[i].pos.y + dv.y * 0.55, 2.4, 7.6);
            } else if kind == EnemyKind::Mimic {
                dv.y = 6.8; // Mimic parkour lateral hop!
            }
            enemies[i].dodge_vec = dv;
            enemies[i].dodge_timer = 0.28;
            enemies[i].dodge_cd = prof.dodge_cd;
        }

        // Check immediate spatial hazards (Molten Cylinder, collapsing weak pillars, barrels, parried bolts)
        let hazard_escape = compute_hazard_escape(&enemies[i], &prof, ctx);

        // -----------------------------------------------------------------
        // TACTICAL STATE SELECTION
        // -----------------------------------------------------------------
        if hazard_escape.is_some() {
            enemies[i].ai_mode = AiMode::EvadeHazard;
            enemies[i].mode_timer = 0.45;
            enemies[i].cover_pos = None;
        } else if enemies[i].mode_timer <= 0.0 {
            let hp_frac = enemies[i].hp / enemies[i].max_hp.max(1.0);
            let reload_push = prof.exploit_reload && (ctx.player_reloading || ctx.player_chambers <= 1);
            let er = if kind == EnemyKind::Monolith { 1.05 } else { 0.65 };

            match kind {
                EnemyKind::Drone => {
                    // Seraphic Drone operates at MID-LONG aerial range — never reads player height through walls!
                    let ref_y = if has_los { ctx.player_pos.y } else { enemies[i].last_seen_player.y };
                    if !has_los {
                        enemies[i].preferred_alt = clamp(ref_y + 5.2 + (prof.tier as f32) * 0.35, 3.8, 9.5);
                        enemies[i].ai_mode = AiMode::Advance;
                        enemies[i].mode_timer = 1.1;
                    } else if dist < prof.min_preferred_range {
                        // Player closed underneath -> climb and pull back to mid-long vantage!
                        enemies[i].preferred_alt = clamp(ref_y + 5.8, 4.2, 9.2);
                        enemies[i].ai_mode = AiMode::Flank;
                        enemies[i].mode_timer = 1.0;
                    } else if reload_push || (prof.tier >= 3 && dist > 18.0 && (enemies[i].strafe_phase * 0.5).sin() > 0.45) {
                        enemies[i].preferred_alt = clamp(ref_y + 4.0, 3.4, 7.4);
                        enemies[i].ai_mode = AiMode::DiveStrafe;
                        enemies[i].mode_timer = 1.35;
                    } else {
                        enemies[i].preferred_alt = clamp(ref_y + 4.6 + (prof.tier as f32) * 0.38, 3.8, 8.6);
                        enemies[i].ai_mode = AiMode::Flank;
                        enemies[i].mode_timer = 1.65;
                    }
                }
                EnemyKind::Stalker => {
                    // Stalker is a MID-CLOSE brawler: pushes into <=17m range, uses cover, kicks up close!
                    if dist > prof.max_fire_range - 1.5 {
                        enemies[i].ai_mode = AiMode::Advance;
                        enemies[i].mode_timer = 0.85;
                    } else {
                        let want_cover = !reload_push
                            && dist > 7.5
                            && (hp_frac < 0.72 || under_crosshair || enemies[i].fire_cd > 1.1)
                            && ((enemies[i].strafe_phase.abs().fract()) < prof.cover_affinity);
                        if want_cover {
                            if let Some(cp) = find_best_cover(
                                enemies[i].pos,
                                ctx.player_pos,
                                er,
                                ctx.arena_radius,
                                ctx.graph,
                                ctx.grid,
                                ctx.molten,
                            ) {
                                enemies[i].cover_pos = Some(cp);
                                enemies[i].ai_mode = AiMode::TakeCover;
                                enemies[i].mode_timer = 1.30;
                            } else {
                                enemies[i].ai_mode = AiMode::Flank;
                                enemies[i].mode_timer = 1.25;
                            }
                        } else if reload_push || dist < 6.5 {
                            enemies[i].ai_mode = AiMode::Suppress;
                            enemies[i].mode_timer = 1.1;
                        } else if !has_los && enemies[i].los_lost_time > 0.6 {
                            enemies[i].ai_mode = AiMode::Flank;
                            enemies[i].mode_timer = 1.35;
                        } else {
                            enemies[i].ai_mode = AiMode::Flank;
                            enemies[i].mode_timer = 1.35;
                        }
                    }
                }
                EnemyKind::Monolith => {
                    // Heavy siege anchor suppresses mid-lanes relentlessly
                    enemies[i].ai_mode = if dist > 15.0 { AiMode::Advance } else { AiMode::Suppress };
                    enemies[i].mode_timer = 1.5;
                }
                EnemyKind::Mimic => {
                    if hp_frac < 0.45 && enemies[i].fire_cd > 0.4 {
                        if let Some(cp) = find_best_cover(
                            enemies[i].pos,
                            ctx.player_pos,
                            er,
                            ctx.arena_radius,
                            ctx.graph,
                            ctx.grid,
                            ctx.molten,
                        ) {
                            enemies[i].cover_pos = Some(cp);
                            enemies[i].ai_mode = AiMode::TakeCover;
                            enemies[i].mode_timer = 0.95;
                        } else {
                            enemies[i].ai_mode = AiMode::Flank;
                            enemies[i].mode_timer = 0.9;
                        }
                    } else {
                        enemies[i].ai_mode = if reload_push { AiMode::Suppress } else { AiMode::Flank };
                        enemies[i].mode_timer = 0.95;
                    }
                }
            }
        }

        // Transition TakeCover -> PeekFire right when weapon is nearly ready to fire!
        if enemies[i].ai_mode == AiMode::TakeCover && enemies[i].fire_cd < 0.45 {
            enemies[i].ai_mode = AiMode::PeekFire;
            enemies[i].mode_timer = 0.85;
        }

        // -----------------------------------------------------------------
        // MOVEMENT & STEERING VECTOR COMPUTATION
        // -----------------------------------------------------------------
        let base_speed = match kind {
            EnemyKind::Drone => 5.0,
            EnemyKind::Stalker => 5.1,
            EnemyKind::Monolith => 2.75,
            EnemyKind::Mimic => 7.6,
        } * prof.move_speed_mult;

        let strafe_rate = match kind {
            EnemyKind::Mimic => 2.6,
            EnemyKind::Drone => 1.85,
            EnemyKind::Stalker => 1.45,
            EnemyKind::Monolith => 0.72,
        } * (0.9 + prof.tier as f32 * 0.08);
        enemies[i].strafe_phase += dt * strafe_rate;

        let er = if kind == EnemyKind::Monolith { 1.05 } else { 0.65 };

        // Compute desired tactical movement direction (Drones now use true 3D obstacle steering!)
        let mut desired_vel = match enemies[i].ai_mode {
            AiMode::EvadeHazard => {
                let esc = hazard_escape.unwrap_or(side * enemies[i].flank_sign);
                let steered = if kind == EnemyKind::Drone {
                    steer_drone_3d(enemies[i].pos, esc, ctx.arena_radius, ctx.graph, ctx.grid)
                } else {
                    steer_around_obstacles(enemies[i].pos, esc, er, prof.tier, ctx.arena_radius, ctx.graph, ctx.grid)
                };
                steered * (base_speed * 1.38)
            }
            AiMode::TakeCover => {
                if let Some(cp) = enemies[i].cover_pos {
                    let to_c = cp - enemies[i].pos;
                    let dc = Vec3::new(to_c.x, 0.0, to_c.z).length();
                    if dc > 0.75 {
                        let steered = steer_around_obstacles(enemies[i].pos, to_c, er, prof.tier, ctx.arena_radius, ctx.graph, ctx.grid);
                        steered * (base_speed * 1.16)
                    } else {
                        Vec3::ZERO
                    }
                } else {
                    side * (enemies[i].flank_sign * base_speed)
                }
            }
            AiMode::PeekFire => {
                // Step cleanly sideways out from cover to acquire firing sightline!
                let peek_dir = if has_los {
                    side * (enemies[i].flank_sign * 0.35)
                } else {
                    let raw = side * enemies[i].flank_sign + dir_xz * 0.45;
                    steer_around_obstacles(enemies[i].pos, raw, er, prof.tier, ctx.arena_radius, ctx.graph, ctx.grid)
                };
                peek_dir * (base_speed * 0.95)
            }
            AiMode::Suppress => {
                let radial = if dist > 11.5 { 0.75 } else if dist < 5.5 { -0.40 } else { 0.15 };
                let raw = dir_xz * radial + side * (enemies[i].strafe_phase.sin() * 0.65);
                let steered = if kind == EnemyKind::Drone {
                    steer_drone_3d(enemies[i].pos, raw, ctx.arena_radius, ctx.graph, ctx.grid)
                } else {
                    steer_around_obstacles(enemies[i].pos, raw, er, prof.tier, ctx.arena_radius, ctx.graph, ctx.grid)
                };
                steered * (base_speed * 0.92)
            }
            AiMode::DiveStrafe => {
                // Seraphic Drone sweeps across player's mid-long flank while actively steering around walls!
                let flank_dir = rot_yaw(dir_xz, flank_angles[i] * 0.55);
                let tangent = Vec3::new(-flank_dir.z, 0.0, flank_dir.x) * enemies[i].flank_sign;
                let radial = if dist > prof.ideal_range + 4.0 {
                    0.75
                } else if dist < prof.min_preferred_range {
                    -0.75
                } else {
                    0.05
                };
                let raw = (dir_xz * radial + tangent * 1.05).normalize_or(dir_xz);
                let steered = if kind == EnemyKind::Drone {
                    steer_drone_3d(enemies[i].pos, raw, ctx.arena_radius, ctx.graph, ctx.grid)
                } else {
                    raw
                };
                steered * (base_speed * 1.20)
            }
            AiMode::Flank => {
                // True Squad Pincer: move toward assigned angular crossfire slot around anchor at role's ideal range!
                let ideal_range = prof.ideal_range.min((ctx.arena_radius - 3.5).max(10.0));
                let mut slot_dir = rot_yaw(-dir_xz, flank_angles[i] * prof.flank_spread_rad * 0.75);
                if kind == EnemyKind::Drone && prof.tier >= 4 && has_los {
                    let behind_p = Vec3::new(-ctx.player_fwd.x, 0.0, -ctx.player_fwd.z).normalize_or(slot_dir);
                    slot_dir = (slot_dir + behind_p * 0.55).normalize_or(slot_dir);
                }
                let anchor = if has_los { ctx.player_pos } else { enemies[i].last_seen_player };
                let slot_pos = anchor + slot_dir * ideal_range;
                let to_slot = slot_pos - enemies[i].pos;
                let raw = if kind == EnemyKind::Drone && has_los && dist < prof.min_preferred_range {
                    (-dir_xz * 0.85 + side * (enemies[i].flank_sign * 0.65)).normalized()
                } else if Vec3::new(to_slot.x, 0.0, to_slot.z).length() > 2.0 {
                    Vec3::new(to_slot.x, 0.0, to_slot.z).normalized()
                } else {
                    side * (enemies[i].flank_sign * (0.65 + 0.35 * enemies[i].strafe_phase.sin()))
                };
                let steered = if kind == EnemyKind::Drone {
                    steer_drone_3d(enemies[i].pos, raw, ctx.arena_radius, ctx.graph, ctx.grid)
                } else {
                    steer_around_obstacles(enemies[i].pos, raw, er, prof.tier, ctx.arena_radius, ctx.graph, ctx.grid)
                };
                steered * base_speed
            }
            AiMode::Advance => {
                // When LOS is lost, navigate toward last_seen_player instead of wallhacking!
                let nav_dir = if has_los {
                    dir_xz
                } else {
                    let to_last = enemies[i].last_seen_player - enemies[i].pos;
                    Vec3::new(to_last.x, 0.0, to_last.z).normalize_or(dir_xz)
                };
                let raw = nav_dir * 0.90 + side * (enemies[i].strafe_phase.sin() * 0.45);
                let steered = if kind == EnemyKind::Drone {
                    steer_drone_3d(enemies[i].pos, raw, ctx.arena_radius, ctx.graph, ctx.grid)
                } else {
                    steer_around_obstacles(enemies[i].pos, raw, er, prof.tier, ctx.arena_radius, ctx.graph, ctx.grid)
                };
                steered * base_speed
            }
        };

        // Squad Anti-Clumping Separation Force (keeps enemies fanned out in crossfire, never overlapping!)
        let mut sep = Vec3::ZERO;
        for &j in &alive_indices {
            if j == i { continue; }
            let delta = enemies[i].pos - positions[j];
            let d2 = delta.x * delta.x + delta.z * delta.z;
            if d2 < 10.5 && d2 > 1e-4 {
                let d = d2.sqrt();
                let push = (1.0 - d / 3.25) * 4.2;
                sep.x += (delta.x / d) * push;
                sep.z += (delta.z / d) * push;
            }
        }
        desired_vel.x += sep.x;
        desired_vel.z += sep.z;

        // Apply reactive dodge burst if active
        if enemies[i].dodge_timer > 0.0 {
            desired_vel += enemies[i].dodge_vec;
        }

        // Pause lateral drift cleanly when winding up a melee kick or staggered
        if enemies[i].stun_timer > 0.0 {
            desired_vel = Vec3::ZERO;
        } else if enemies[i].kick_windup > 0.0 {
            desired_vel = dir_xz * (base_speed * 0.25);
        } else if enemies[i].kick_active > 0.0 {
            desired_vel = dir_xz * (base_speed * 0.72);
        }

        // Smooth velocity damping & position integration
        let accel = if enemies[i].dodge_timer > 0.0 { 14.0 } else { 6.5 + prof.tier as f32 * 0.7 };
        enemies[i].vel.x = damp(enemies[i].vel.x, desired_vel.x, accel, dt);
        enemies[i].vel.z = damp(enemies[i].vel.z, desired_vel.z, accel, dt);
        if kind == EnemyKind::Drone {
            // Smooth 3D altitude controller for Seraphic Drone (scales cleanly for multi-tier Floors 3-5!)
            let target_y = clamp(
                enemies[i].preferred_alt + (enemies[i].strafe_phase * 0.85).sin() * 0.75,
                2.8,
                13.5,
            );
            let vy_cmd = (target_y - enemies[i].pos.y) * 2.8 + desired_vel.y;
            enemies[i].vel.y = damp(enemies[i].vel.y, clamp(vy_cmd, -6.5, 6.5), 5.0, dt);
        } else {
            // Apply ground gravity (and optional Mimic agile parkour / terrace-climb hops!)
            if enemies[i].dodge_timer > 0.24 && enemies[i].dodge_vec.y > 1.0 && enemies[i].vel.y.abs() < 0.25 {
                enemies[i].vel.y = enemies[i].dodge_vec.y;
            } else if kind == EnemyKind::Mimic
                && enemies[i].jump_cd <= 0.0
                && enemies[i].vel.y.abs() < 0.25
                && (ctx.player_pos.y > enemies[i].pos.y + 1.35 || (has_los && dist < 18.0 && enemies[i].strafe_phase.sin().abs() > 0.85))
            {
                // APEX Mimic parkour hop (higher leap when climbing after an elevated player!)
                enemies[i].vel.y = if ctx.player_pos.y > enemies[i].pos.y + 1.35 { 10.6 } else { 7.4 };
                enemies[i].jump_cd = if ctx.player_pos.y > enemies[i].pos.y + 1.35 { 1.45 } else { 2.35 };
            }
            enemies[i].vel.y -= 18.0 * dt;
        }

        let prev_pos = enemies[i].pos;
        enemies[i].pos += enemies[i].vel * dt;

        // World bounds, watertight 3D obstacle collision resolution & central shaft protection
        if kind == EnemyKind::Drone {
            // Watertight 3D swept + 3-axis AABB collision against ALL walls, pillars, ceilings & bridges!
            let mut p = enemies[i].pos;
            let mut v = enemies[i].vel;
            resolve_drone_3d_collision(prev_pos, &mut p, &mut v, ctx.arena_radius, ctx.graph, ctx.grid);
            enemies[i].pos = p;
            enemies[i].vel = v;
        } else {
            let lim = ctx.arena_radius - 1.6;
            enemies[i].pos.x = clamp(enemies[i].pos.x, -lim, lim);
            enemies[i].pos.z = clamp(enemies[i].pos.z, -lim, lim);

            let mut ecands = Vec::with_capacity(8);
            let y_bot = enemies[i].pos.y + 0.1;
            let y_top = enemies[i].pos.y + 1.8;
            let query_eb = Aabb::new(
                Vec3::new(enemies[i].pos.x - er, y_bot, enemies[i].pos.z - er),
                Vec3::new(enemies[i].pos.x + er, y_top, enemies[i].pos.z + er),
            );
            ctx.grid.query_aabb(query_eb, &mut ecands);
            for si in ecands {
                let n = &ctx.graph.nodes[si as usize];
                if n.collapsed { continue; }
                let b = n.bounds;
                let eb = Aabb::new(
                    Vec3::new(enemies[i].pos.x - er, y_bot, enemies[i].pos.z - er),
                    Vec3::new(enemies[i].pos.x + er, y_top, enemies[i].pos.z + er),
                );
                if eb.intersects(b) && b.size().y >= 0.85 {
                    let ox_l = eb.max.x - b.min.x;
                    let ox_r = b.max.x - eb.min.x;
                    let oz_n = eb.max.z - b.min.z;
                    let oz_f = b.max.z - eb.min.z;
                    if ox_l.min(ox_r) <= oz_n.min(oz_f) {
                        if ox_l < ox_r { enemies[i].pos.x = b.min.x - er; } else { enemies[i].pos.x = b.max.x + er; }
                        enemies[i].vel.x = 0.0;
                    } else {
                        if oz_n < oz_f { enemies[i].pos.z = b.min.z - er; } else { enemies[i].pos.z = b.max.z + er; }
                        enemies[i].vel.z = 0.0;
                    }
                }
            }
            // Keep ground enemies out of the central elevator shaft void
            if enemies[i].pos.x.abs() < 3.8 && enemies[i].pos.z.abs() < 3.8 {
                if enemies[i].pos.x.abs() > enemies[i].pos.z.abs() {
                    enemies[i].pos.x = enemies[i].pos.x.signum() * 3.9;
                } else {
                    enemies[i].pos.z = enemies[i].pos.z.signum() * 3.9;
                }
            }
            // Ground support check across both main arena floor and elevated brutalist terraces!
            let mut floor_y = 0.05f32;
            let foot_probe = Ray::new(
                Vec3::new(enemies[i].pos.x, enemies[i].pos.y + 0.95, enemies[i].pos.z),
                Vec3::new(0.0, -1.0, 0.0),
            );
            if let Some(hit) = raycast_slabs(ctx.graph, ctx.grid, foot_probe, 1.35) {
                if hit.normal.y > 0.65 && hit.point.y >= -0.2 {
                    floor_y = hit.point.y + 0.02;
                }
            }
            if enemies[i].pos.y <= floor_y && enemies[i].vel.y <= 0.0 {
                enemies[i].pos.y = floor_y;
                enemies[i].vel.y = 0.0;
            }
        }

        // Update smooth procedural animations (leg stride for Enemy 1, majestic wingbeats & banking for Enemy 2!)
        let horiz_spd = Vec3::new(enemies[i].vel.x, 0.0, enemies[i].vel.z).length();
        if kind == EnemyKind::Drone {
            let wing_rate = 3.2 + (horiz_spd * 0.25) + if enemies[i].ai_mode == AiMode::DiveStrafe { 1.4 } else { 0.0 };
            enemies[i].anim_phase += dt * wing_rate;
            let lat_v = enemies[i].vel.dot(side);
            let target_bank = clamp(-lat_v * 0.065, -0.45, 0.45);
            enemies[i].bank_roll = damp(enemies[i].bank_roll, target_bank, 8.0, dt);
            let target_sweep = if matches!(enemies[i].ai_mode, AiMode::DiveStrafe | AiMode::EvadeHazard) || enemies[i].dodge_timer > 0.0 {
                1.0
            } else {
                clamp((horiz_spd - 3.0) * 0.14, 0.0, 0.65)
            };
            enemies[i].dive_sweep = damp(enemies[i].dive_sweep, target_sweep, 7.0, dt);
        } else {
            enemies[i].anim_phase += dt * (horiz_spd * 1.45).max(0.8);
        }

        // -----------------------------------------------------------------
        // WEAPON TELEGRAPH, SPEED-DODGEABLE LEAD & FAIR MULTI-TIER PATTERNS
        // -----------------------------------------------------------------
        let (base_proj_speed, base_dmg, style, base_cd) = match kind {
            EnemyKind::Drone => (17.5, 8.8, ProjectileStyle::CrimsonLance, 2.75),
            EnemyKind::Stalker => (16.5, 8.8, ProjectileStyle::AmberPlasma, 2.50),
            EnemyKind::Monolith => (14.0, 14.5, ProjectileStyle::AmberPlasma, 3.35),
            EnemyKind::Mimic => (21.5, 11.2, ProjectileStyle::CyanMimic, 1.55),
        };
        let proj_speed = base_proj_speed * prof.proj_speed_mult;
        let daily_dmg_mult = if ctx.daily_nerf { 0.80 } else { 1.0 };
        let daily_cd_mult = if ctx.daily_nerf { 1.22 } else { 1.0 };
        let dmg = base_dmg * (1.0 + (prof.tier - 1) as f32 * 0.035) * daily_dmg_mult;

        // Skip ranged firing while stunned, kicking, or reloading
        if enemies[i].stun_timer > 0.0 || enemies[i].kick_windup > 0.0 || enemies[i].kick_active > 0.0 || enemies[i].reload_t > 0.0 {
            continue;
        }
        // Role range gate: Stalkers do NOT snipe across the map (mid-close only!), and use melee kick up close!
        let in_ranged_band = dist <= prof.max_fire_range
            && (prof.melee_kick_range <= 0.1 || horiz_dist > prof.melee_kick_range * 0.85);

        // Compute world muzzle position matching the sculpted 3D models!
        let muzzle_origin = match kind {
            EnemyKind::Stalker => {
                let r = slab_math::Quat::from_axis_angle(Vec3::Y, enemies[i].yaw);
                enemies[i].pos + r.rotate(Vec3::new(0.74, 1.05, -0.92))
            }
            EnemyKind::Monolith => {
                let r = slab_math::Quat::from_axis_angle(Vec3::Y, enemies[i].yaw);
                enemies[i].pos + r.rotate(Vec3::new(1.05, 1.48, -1.30))
            }
            EnemyKind::Drone => {
                let r = slab_math::Quat::from_axis_angle(Vec3::Y, enemies[i].yaw);
                enemies[i].pos + r.rotate(Vec3::new(0.0, 0.12, -0.42))
            }
            EnemyKind::Mimic => origin + dir_to_p * 0.6,
        };
        // Strict muzzle-clearance gate: NEVER let a clipped muzzle or corner poke shoot through a solid wall!
        let muzzle_clear = has_los
            && has_unobstructed_line(origin, muzzle_origin, ctx.graph, ctx.grid)
            && has_unobstructed_line(muzzle_origin, p_target, ctx.graph, ctx.grid);

        // Case A: Mid-burst continuation shots (blends lazily from locked burst_aim so dashing dodges bursts!)
        if enemies[i].burst_left > 0 {
            enemies[i].burst_cd -= dt;
            enemies[i].charge_t = 0.85;
            if enemies[i].burst_cd <= 0.0 {
                enemies[i].burst_left -= 1;
                enemies[i].burst_cd = match kind {
                    EnemyKind::Stalker => (0.185 - (prof.tier as f32) * 0.008).max(0.135),
                    EnemyKind::Drone => 0.19,
                    EnemyKind::Mimic => 0.15,
                    EnemyKind::Monolith => 0.20,
                };
                enemies[i].fire_recoil = 1.0;
                if matches!(kind, EnemyKind::Stalker | EnemyKind::Monolith) {
                    enemies[i].cannon_roll += PI * 0.5;
                }
                if kind == EnemyKind::Mimic && enemies[i].burst_left == 0 {
                    enemies[i].reload_t = 0.78;
                }

                if muzzle_clear && in_ranged_band {
                    let fresh_aim = compute_lead_aim(
                        muzzle_origin,
                        p_target,
                        ctx.player_vel,
                        ctx.player_grounded,
                        proj_speed,
                        prof.lead_accuracy,
                        prof.track_air_gravity,
                    );
                    // Inertial aim tracking during burst: only tracks 28% toward new angle so fast strafing escapes!
                    let blended = (enemies[i].burst_aim * 0.72 + fresh_aim * 0.28).normalize_or(fresh_aim);
                    enemies[i].burst_aim = blended;

                    let shots_done = prof.burst_count.saturating_sub(enemies[i].burst_left);
                    let micro_yaw = if kind == EnemyKind::Stalker {
                        ((shots_done as f32) - 1.0) * 0.022
                    } else {
                        0.0
                    };
                    let d = rot_yaw(blended, micro_yaw);
                    out.spawned_projectiles.push(Projectile {
                        pos: muzzle_origin,
                        vel: d * proj_speed,
                        from_player: false,
                        parried: false,
                        style,
                        life: 3.4,
                        damage: dmg,
                        radius: 0.35,
                    });
                    out.muzzle_flashes.push((muzzle_origin, style));
                }
            }
            continue;
        }

        // Case B: Main attack cooldown & diegetic glow telegraphing
        enemies[i].fire_cd -= dt;
        let telegraph_window = 0.48;
        if enemies[i].fire_cd < telegraph_window && enemies[i].fire_cd > 0.0 && muzzle_clear && in_ranged_band {
            enemies[i].charge_t = (1.0 - enemies[i].fire_cd / telegraph_window).clamp(0.0, 1.0);
        } else {
            enemies[i].charge_t = damp(enemies[i].charge_t, 0.0, 10.0, dt);
        }

        if enemies[i].fire_cd <= 0.0 && in_ranged_band {
            // High-IQ Environmental Trap #1 (Mimic & Tier 6 APEX when NOT daily nerfed): shoot explosive barrels!
            if !ctx.daily_nerf && (prof.tier >= 6 || kind == EnemyKind::Mimic) && has_los {
                if let Some((bi, bdir)) = try_barrel_trap(muzzle_origin, ctx) {
                    enemies[i].fire_cd = if kind == EnemyKind::Mimic { 1.05 } else { 1.65 };
                    enemies[i].fire_recoil = 1.0;
                    enemies[i].charge_t = 0.0;
                    out.barrel_shots.push((muzzle_origin, bi));
                    out.spawned_projectiles.push(Projectile {
                        pos: muzzle_origin,
                        vel: bdir * (proj_speed * 1.08),
                        from_player: false,
                        parried: false,
                        style,
                        life: 1.8,
                        damage: dmg,
                        radius: 0.34,
                    });
                    out.muzzle_flashes.push((muzzle_origin, style));
                    continue;
                }
            }

            // High-IQ Environmental Trap #2 (Mimic & Tier 6 APEX Stalker when NOT daily nerfed): drop WeakPillar overhangs!
            if !ctx.daily_nerf && (kind == EnemyKind::Mimic || (prof.tier >= 6 && kind == EnemyKind::Stalker)) && has_los {
                if let Some((sid, pdir)) = try_mimic_pillar_trap(muzzle_origin, ctx) {
                    enemies[i].fire_cd = if kind == EnemyKind::Mimic { 1.00 } else { 1.75 };
                    enemies[i].fire_recoil = 1.0;
                    enemies[i].charge_t = 0.0;
                    out.pillar_shots.push((muzzle_origin, sid, 48.0));
                    out.spawned_projectiles.push(Projectile {
                        pos: muzzle_origin,
                        vel: pdir * (proj_speed * 1.08),
                        from_player: false,
                        parried: false,
                        style,
                        life: 2.2,
                        damage: dmg,
                        radius: 0.34,
                    });
                    out.muzzle_flashes.push((muzzle_origin, style));
                    continue;
                }
            }

            // APEX Mimic Corner-Bank Ricochet Shot when player hides behind concrete cover!
            if kind == EnemyKind::Mimic && !has_los && enemies[i].mimic_bank_cd <= 0.0 && dist < 34.0 {
                if let Some(bank_dir) = try_mimic_bank_shot(muzzle_origin, p_target, ctx) {
                    enemies[i].fire_cd = 1.15;
                    enemies[i].mimic_bank_cd = 3.2;
                    enemies[i].fire_recoil = 1.0;
                    enemies[i].charge_t = 0.0;
                    out.mimic_bank_shots.push((muzzle_origin, bank_dir));
                    out.muzzle_flashes.push((muzzle_origin, ProjectileStyle::CyanMimic));
                    continue;
                }
            }

            if muzzle_clear && volleys_started_this_tick < max_simultaneous_starts {
                volleys_started_this_tick += 1;
                let jitter = ((enemies[i].strafe_phase * 7.13).sin() * 0.14) + 1.0;
                enemies[i].fire_cd = (base_cd * prof.fire_cd_mult * daily_cd_mult * jitter).max(1.05);
                enemies[i].fire_recoil = 1.0;
                enemies[i].charge_t = 0.0;
                if matches!(kind, EnemyKind::Stalker | EnemyKind::Monolith) {
                    enemies[i].cannon_roll += PI * 0.5;
                }

                let aim = compute_lead_aim(
                    muzzle_origin,
                    p_target,
                    ctx.player_vel,
                    ctx.player_grounded,
                    proj_speed,
                    prof.lead_accuracy,
                    prof.track_air_gravity,
                );
                enemies[i].burst_aim = aim;

                match kind {
                    EnemyKind::Stalker => {
                        out.spawned_projectiles.push(Projectile {
                            pos: muzzle_origin,
                            vel: aim * proj_speed,
                            from_player: false,
                            parried: false,
                            style,
                            life: 3.4,
                            damage: dmg,
                            radius: 0.35,
                        });
                        if prof.burst_count > 1 {
                            enemies[i].burst_left = prof.burst_count - 1;
                            enemies[i].burst_cd = (0.185 - (prof.tier as f32) * 0.008).max(0.135);
                        }
                    }
                    EnemyKind::Drone => {
                        let spread = prof.spread_deg.to_radians();
                        match prof.burst_count {
                            1 => {
                                out.spawned_projectiles.push(Projectile {
                                    pos: muzzle_origin,
                                    vel: aim * proj_speed,
                                    from_player: false,
                                    parried: false,
                                    style,
                                    life: 3.3,
                                    damage: dmg,
                                    radius: 0.33,
                                });
                            }
                            2 => {
                                let r = slab_math::Quat::from_axis_angle(Vec3::Y, enemies[i].yaw);
                                for (sgn, wx) in [(-1.0f32, -0.78f32), (1.0f32, 0.78f32)] {
                                    let cand_w = enemies[i].pos + r.rotate(Vec3::new(wx, 0.12, -0.15));
                                    // Never spawn wing bolt inside/behind a wall — fall back to verified clear muzzle_origin!
                                    let w_orig = if has_unobstructed_line(origin, cand_w, ctx.graph, ctx.grid) {
                                        cand_w
                                    } else {
                                        muzzle_origin
                                    };
                                    let d = rot_yaw(aim, sgn * spread * 0.55);
                                    out.spawned_projectiles.push(Projectile {
                                        pos: w_orig,
                                        vel: d * proj_speed,
                                        from_player: false,
                                        parried: false,
                                        style,
                                        life: 3.3,
                                        damage: dmg * 0.85,
                                        radius: 0.31,
                                    });
                                }
                            }
                            _ => {
                                for &sgn in &[-1.0f32, 0.0, 1.0] {
                                    let d = rot_yaw(aim, sgn * spread * 0.75);
                                    out.spawned_projectiles.push(Projectile {
                                        pos: muzzle_origin,
                                        vel: d * proj_speed,
                                        from_player: false,
                                        parried: false,
                                        style,
                                        life: 3.3,
                                        damage: dmg * 0.80,
                                        radius: 0.31,
                                    });
                                }
                            }
                        }
                    }
                    EnemyKind::Monolith => {
                        let n = prof.burst_count as i32;
                        let step = prof.spread_deg.to_radians();
                        let half = (n - 1) as f32 * 0.5;
                        for k in 0..n {
                            let ang = (k as f32 - half) * step;
                            let d = rot_yaw(aim, ang);
                            out.spawned_projectiles.push(Projectile {
                                pos: muzzle_origin,
                                vel: d * proj_speed,
                                from_player: false,
                                parried: false,
                                style,
                                life: 3.5,
                                damage: dmg * 0.85,
                                radius: 0.40,
                            });
                        }
                    }
                    EnemyKind::Mimic => {
                        out.spawned_projectiles.push(Projectile {
                            pos: muzzle_origin,
                            vel: aim * proj_speed,
                            from_player: false,
                            parried: false,
                            style,
                            life: 3.4,
                            damage: dmg,
                            radius: 0.35,
                        });
                        enemies[i].burst_left = prof.burst_count.saturating_sub(1);
                        enemies[i].burst_cd = 0.14;
                    }
                }
                out.muzzle_flashes.push((muzzle_origin, style));
            } else {
                // Retry quickly once LOS opens or stagger slot clears
                enemies[i].fire_cd = 0.28;
            }
        }
    }

    out
}
