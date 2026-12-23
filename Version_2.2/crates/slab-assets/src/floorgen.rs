use slab_math::{palette, Aabb, Rng, Vec3};

pub const MAX_SOLO_FLOORS: u32 = 8;

/// Complex architectural sector pool (`Sectors 3..=8`) used for randomized Daily Seed & Duel vs Mimic arenas!
pub const COMPLEX_SECTORS: [u32; 6] = [3, 4, 5, 6, 7, 8];

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum SymmetryMode {
    None,
    Rotational180,
}

#[derive(Copy, Clone, Debug)]
pub struct FloorGenParams {
    pub seed: u64,
    pub floor_depth: u32,
    pub radius_m: f32,
    pub symmetry: SymmetryMode,
    pub enemy_budget: u32,
}

fn sector_radius_for(depth: u32) -> f32 {
    match depth.clamp(1, MAX_SOLO_FLOORS) {
        1 => 20.0,
        2 => 25.0,
        3 => 29.5,
        4 => 34.0,
        5 => 38.0,
        6 => 40.0,
        7 => 42.0,
        _ => 44.0,
    }
}

/// Picks a deterministic-from-seed complex map sector (`3..=8`), optionally avoiding `avoid_sector`.
pub fn pick_complex_sector(seed: u64, avoid_sector: Option<u32>) -> u32 {
    let mut mix = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    mix = (mix ^ (mix >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mix = (mix ^ (mix >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mix ^= mix >> 31;
    let idx = (mix as usize) % COMPLEX_SECTORS.len();
    let mut picked = COMPLEX_SECTORS[idx];
    if avoid_sector == Some(picked) {
        picked = COMPLEX_SECTORS[(idx + 1) % COMPLEX_SECTORS.len()];
    }
    picked
}

impl FloorGenParams {
    pub fn for_solo(seed: u64, depth: u32) -> Self {
        let d = depth.clamp(1, MAX_SOLO_FLOORS);
        let radius_m = sector_radius_for(d);
        let enemy_budget = match d {
            1 => 6,
            2 => 7,
            3 => 8,
            4 => 9,
            5 => 10,
            6 => 11,
            7 => 12,
            _ => 13,
        };
        Self {
            seed,
            floor_depth: d,
            radius_m,
            symmetry: SymmetryMode::None,
            enemy_budget,
        }
    }

    /// Daily Seed always generates a randomized COMPLEX multi-tier arena (`Sectors 3..=8`) with balanced tactical enemies.
    pub fn for_daily(seed: u64) -> Self {
        Self::for_daily_avoiding(seed, None)
    }

    pub fn for_daily_avoiding(seed: u64, avoid_sector: Option<u32>) -> Self {
        let sector = pick_complex_sector(seed, avoid_sector);
        Self {
            seed,
            floor_depth: sector,
            radius_m: sector_radius_for(sector),
            symmetry: SymmetryMode::None,
            enemy_budget: 8,
        }
    }

    /// Duel vs Mimic always generates a randomized COMPLEX multi-tier arena (`Sectors 3..=8`) for high-IQ cat-and-mouse duels.
    pub fn for_duel_mimic(seed: u64) -> Self {
        Self::for_duel_mimic_avoiding(seed, None)
    }

    pub fn for_duel_mimic_avoiding(seed: u64, avoid_sector: Option<u32>) -> Self {
        let sector = pick_complex_sector(seed ^ 0xA5A5_5A5A_1357_2468, avoid_sector);
        Self {
            seed,
            floor_depth: sector,
            radius_m: sector_radius_for(sector),
            symmetry: SymmetryMode::None,
            enemy_budget: 0,
        }
    }

    /// Online 1v1 Multiplayer keeps the strictly 180-degree symmetric Mirror Vault for fair competitive spawns.
    pub fn for_duel(seed: u64) -> Self {
        Self {
            seed,
            floor_depth: 1,
            radius_m: 22.0,
            symmetry: SymmetryMode::Rotational180,
            enemy_budget: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SlabSpec {
    pub bounds: Aabb,
    pub role: u8, // Matches slab_physics::SlabRole discriminant
    pub tint: [f32; 3],
    pub hazard_band: bool,
    pub max_hp: f32,
}

#[derive(Clone, Debug)]
pub struct FloorBlueprint {
    pub seed: u64,
    pub sector_name: &'static str,
    pub slabs: Vec<SlabSpec>,
    pub support_edges: Vec<(u32, u32)>,
    pub relay_positions: [Vec3; 3],
    pub player_spawns: [Vec3; 2],
    pub enemy_spawns: Vec<(Vec3, u8)>, // (pos, kind: 0=drone, 1=stalker, 2=monolith)
    pub spawn_anchors: Vec<(Vec3, bool)>, // (pos, is_aerial: true=drone, false=grounded)
    pub rubble_spawns: Vec<Vec3>,
    pub barrel_positions: Vec<Vec3>,
    pub skylight_dir: Vec3,
    pub shaft_floor_y: f32,
    pub arena_radius: f32,
    pub max_height: f32,
}

const ROLE_FOUNDATION: u8 = 0;
const ROLE_LOAD_PILLAR: u8 = 1;
const ROLE_WEAK_PILLAR: u8 = 2;
const ROLE_CEILING: u8 = 3;
const ROLE_CATWALK: u8 = 4;
const ROLE_OUTER_WALL: u8 = 5;
const ROLE_WEAK_WALL: u8 = 6;

const SHAFT_HALF: f32 = 3.0;

/// Returns `true` when an axis-aligned upright cylinder/box standing at `pos`
/// with horizontal half-extent `radius` and vertical span `[pos.y + 0.02, pos.y + height]`
/// does not intersect any solid slab in `slabs`.
pub fn is_point_clear_of_slabs(pos: Vec3, radius: f32, height: f32, slabs: &[SlabSpec]) -> bool {
    let query = Aabb::new(
        Vec3::new(pos.x - radius, pos.y + 0.02, pos.z - radius),
        Vec3::new(pos.x + radius, pos.y + height, pos.z + radius),
    );
    !slabs.iter().any(|s| s.bounds.intersects(query))
}

/// Checks that a grounded spot has solid slab support directly underneath all four footprint
/// corners (within `[pos.y - 0.14, pos.y + 0.02]`), lies inside arena walls, stays outside the
/// central elevator shaft void, and is clear of slabs above `pos.y + 0.02`.
fn is_walkable_ground_spot(
    pos: Vec3,
    radius: f32,
    height: f32,
    arena_r: f32,
    slabs: &[SlabSpec],
) -> bool {
    let lim = arena_r - radius - 1.35;
    if pos.x.abs() > lim || pos.z.abs() > lim {
        return false;
    }
    // Never place grounded spawns or entities over the central elevator shaft pit.
    let shaft_pad = SHAFT_HALF + radius + 0.65;
    if pos.x.abs() < shaft_pad && pos.z.abs() < shaft_pad {
        return false;
    }
    if !is_point_clear_of_slabs(pos, radius, height, slabs) {
        return false;
    }
    let foot = (radius * 0.45).max(0.2);
    let corners = [
        (pos.x - foot, pos.z - foot),
        (pos.x + foot, pos.z - foot),
        (pos.x - foot, pos.z + foot),
        (pos.x + foot, pos.z + foot),
    ];
    corners.iter().all(|&(cx, cz)| {
        slabs.iter().any(|s| {
            cx >= s.bounds.min.x + 0.02
                && cx <= s.bounds.max.x - 0.02
                && cz >= s.bounds.min.z + 0.02
                && cz <= s.bounds.max.z - 0.02
                && s.bounds.max.y >= pos.y - 0.14
                && s.bounds.max.y <= pos.y + 0.02
        })
    })
}

/// Checks that an aerial Drone spawn/anchor point centered at `pos` is inside the arena,
/// away from the central elevator shaft column, and unobstructed by slabs.
fn is_aerial_spot_clear(pos: Vec3, radius: f32, arena_r: f32, slabs: &[SlabSpec]) -> bool {
    let lim = arena_r - radius - 1.6;
    if pos.x.abs() > lim || pos.z.abs() > lim {
        return false;
    }
    if pos.x.abs() < 3.6 && pos.z.abs() < 3.6 {
        return false;
    }
    if pos.y < 3.4 || pos.y > 9.8 {
        return false;
    }
    is_point_clear_of_slabs(
        Vec3::new(pos.x, pos.y - 0.85, pos.z),
        radius,
        1.85,
        slabs,
    )
}

struct FloorBuilder {
    r: f32,
    wall_h: f32,
    slabs: Vec<SlabSpec>,
    edges: Vec<(u32, u32)>,
    floor_id: u32,
    overhang_sites: Vec<Vec3>,
    elevated_deck_spots: Vec<Vec3>,
}

impl FloorBuilder {
    fn new(r: f32, wall_h: f32) -> Self {
        Self {
            r,
            wall_h,
            slabs: Vec::with_capacity(280),
            edges: Vec::with_capacity(128),
            floor_id: 0,
            overhang_sites: Vec::new(),
            elevated_deck_spots: Vec::new(),
        }
    }

    fn push(
        &mut self,
        bounds: Aabb,
        role: u8,
        tint: [f32; 3],
        hazard_band: bool,
        max_hp: f32,
    ) -> u32 {
        let id = self.slabs.len() as u32;
        self.slabs.push(SlabSpec {
            bounds,
            role,
            tint,
            hazard_band,
            max_hp,
        });
        id
    }

    fn edge(&mut self, below: u32, above: u32) {
        self.edges.push((below, above));
    }

    /// Builds the 4 carved arena floor slabs, deep elevator shaft sump walls,
    /// 4 corner shaft frame columns, outer brutalist retaining walls, and perimeter buttresses.
    fn build_shell(
        &mut self,
        floor_tint: [f32; 3],
        wall_tint: [f32; 3],
        dark_tint: [f32; 3],
        buttress_tint: [f32; 3],
        buttress_steps: i32,
        shaft_col_h: f32,
    ) {
        let r = self.r;
        let s = SHAFT_HALF;
        let wall_h = self.wall_h;

        // 1. Arena foundation floor carved around the central 6x6m living elevator shaft void.
        self.floor_id = self.push(
            Aabb::new(Vec3::new(-r, -1.5, -r), Vec3::new(-s, 0.0, r)),
            ROLE_FOUNDATION,
            floor_tint,
            false,
            9999.0,
        );
        self.push(
            Aabb::new(Vec3::new(s, -1.5, -r), Vec3::new(r, 0.0, r)),
            ROLE_FOUNDATION,
            floor_tint,
            false,
            9999.0,
        );
        self.push(
            Aabb::new(Vec3::new(-s, -1.5, -r), Vec3::new(s, 0.0, -s)),
            ROLE_FOUNDATION,
            floor_tint,
            false,
            9999.0,
        );
        self.push(
            Aabb::new(Vec3::new(-s, -1.5, s), Vec3::new(s, 0.0, r)),
            ROLE_FOUNDATION,
            floor_tint,
            false,
            9999.0,
        );

        // Deep abyssal elevator shaft sump walls (y = -24.0..-1.5) outside [-3.0, +3.0].
        self.push(
            Aabb::new(Vec3::new(-s - 0.6, -24.0, -s - 0.6), Vec3::new(-s, -1.5, s + 0.6)),
            ROLE_OUTER_WALL,
            dark_tint,
            false,
            9999.0,
        );
        self.push(
            Aabb::new(Vec3::new(s, -24.0, -s - 0.6), Vec3::new(s + 0.6, -1.5, s + 0.6)),
            ROLE_OUTER_WALL,
            dark_tint,
            false,
            9999.0,
        );
        self.push(
            Aabb::new(Vec3::new(-s, -24.0, -s - 0.6), Vec3::new(s, -1.5, -s)),
            ROLE_OUTER_WALL,
            dark_tint,
            false,
            9999.0,
        );
        self.push(
            Aabb::new(Vec3::new(-s, -24.0, s), Vec3::new(s, -1.5, s + 0.6)),
            ROLE_OUTER_WALL,
            dark_tint,
            false,
            9999.0,
        );

        // 4 slim load-bearing corner columns framing the elevator shaft (keeps all 4x 6.2m egress lanes open!).
        for &(sx, sz) in &[(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            self.push(
                Aabb::from_center_half(
                    Vec3::new(sx * 3.50, shaft_col_h * 0.5, sz * 3.50),
                    Vec3::new(0.45, shaft_col_h * 0.5, 0.45),
                ),
                ROLE_LOAD_PILLAR,
                dark_tint,
                true,
                9999.0,
            );
        }

        // 2. Monumental brutalist outer retaining walls.
        let wt = 1.4;
        self.push(
            Aabb::new(Vec3::new(-r - wt, -1.5, -r - wt), Vec3::new(-r, wall_h, r + wt)),
            ROLE_OUTER_WALL,
            wall_tint,
            false,
            9999.0,
        );
        self.push(
            Aabb::new(Vec3::new(r, -1.5, -r - wt), Vec3::new(r + wt, wall_h, r + wt)),
            ROLE_OUTER_WALL,
            wall_tint,
            false,
            9999.0,
        );
        self.push(
            Aabb::new(Vec3::new(-r, -1.5, -r - wt), Vec3::new(r, wall_h, -r)),
            ROLE_OUTER_WALL,
            wall_tint,
            false,
            9999.0,
        );
        self.push(
            Aabb::new(Vec3::new(-r, -1.5, r), Vec3::new(r, wall_h, r + wt)),
            ROLE_OUTER_WALL,
            wall_tint,
            false,
            9999.0,
        );

        // 3. Rhythmic architectural perimeter buttresses.
        let n = buttress_steps.max(1);
        for i in -n..=n {
            let frac = if n > 0 { (i as f32) / (n as f32) } else { 0.0 };
            let off = frac * (r * 0.72);
            for side in [-1.0f32, 1.0f32] {
                self.push(
                    Aabb::new(
                        Vec3::new(side * r - 0.85, 0.0, off - 0.9),
                        Vec3::new(side * r + 0.85, wall_h + 1.0, off + 0.9),
                    ),
                    ROLE_LOAD_PILLAR,
                    buttress_tint,
                    false,
                    9999.0,
                );
                self.push(
                    Aabb::new(
                        Vec3::new(off - 0.9, 0.0, side * r - 0.85),
                        Vec3::new(off + 0.9, wall_h + 1.0, side * r + 0.85),
                    ),
                    ROLE_LOAD_PILLAR,
                    buttress_tint,
                    false,
                    9999.0,
                );
            }
        }
    }

    /// Adds a smooth axis-aligned stepped concrete staircase starting at `(start_x, start_z)`
    /// and climbing in direction `(dir_x, dir_z)` (unit axis vector) from `y_bot` to `y_top`.
    /// Enforces step rise `<= 0.54m` and tread depth `>= 0.80m` for silky player `step_height = 0.58m`.
    #[allow(clippy::too_many_arguments)]
    fn add_staircase(
        &mut self,
        start_x: f32,
        start_z: f32,
        dir_x: f32,
        dir_z: f32,
        y_bot: f32,
        y_top: f32,
        width: f32,
        steps: usize,
        tread: f32,
        solid_to_ground: bool,
        tint: [f32; 3],
    ) {
        let rise = (y_top - y_bot) / (steps as f32);
        debug_assert!(rise <= 0.541, "stair step rise {rise:.3} exceeds 0.54m");
        debug_assert!(tread >= 0.799, "stair tread {tread:.3} below 0.80m");
        let half_w = width * 0.5;
        let half_t = tread * 0.5 + 0.04; // Tiny overlap eliminates micro-seams

        for st in 0..steps {
            let h_top = y_bot + (st as f32 + 1.0) * rise;
            let h_bot = if solid_to_ground {
                0.0
            } else {
                (y_bot + (st as f32) * rise - 0.52).max(0.0)
            };
            let d = (st as f32 + 0.5) * tread;
            let cx = start_x + dir_x * d;
            let cz = start_z + dir_z * d;
            let (hx, hz) = if dir_x.abs() > 0.5 {
                (half_t, half_w)
            } else {
                (half_w, half_t)
            };
            self.push(
                Aabb::new(
                    Vec3::new(cx - hx, h_bot, cz - hz),
                    Vec3::new(cx + hx, h_top, cz + hz),
                ),
                ROLE_FOUNDATION,
                tint,
                false,
                9999.0,
            );
        }
    }

    /// Adds a destructible WeakPillar supporting an overhead Ceiling trap (and optional cascading upper deck).
    /// Returns the WeakPillar slab ID.
    #[allow(clippy::too_many_arguments)]
    fn add_weak_pillar_trap(
        &mut self,
        x: f32,
        z: f32,
        base_y: f32,
        pillar_h: f32,
        support_id: u32,
        ceil_half: Vec3,
        pillar_tint: [f32; 3],
        ceil_tint: [f32; 3],
        upper_tint: [f32; 3],
        upper_deck: Option<(Vec3, Vec3)>, // (offset_from_ceil_top_center, half_extents)
        hp: f32,
    ) -> u32 {
        let pid = self.push(
            Aabb::from_center_half(
                Vec3::new(x, base_y + pillar_h * 0.5, z),
                Vec3::new(0.80, pillar_h * 0.5, 0.80),
            ),
            ROLE_WEAK_PILLAR,
            pillar_tint,
            true,
            hp,
        );
        self.edge(support_id, pid);

        let ceil_cy = base_y + pillar_h + ceil_half.y;
        let c1 = self.push(
            Aabb::from_center_half(Vec3::new(x, ceil_cy, z), ceil_half),
            ROLE_CEILING,
            ceil_tint,
            true,
            120.0,
        );
        self.edge(pid, c1);

        if let Some((off, uhalf)) = upper_deck {
            let ucenter = Vec3::new(
                x + off.x,
                base_y + pillar_h + ceil_half.y * 2.0 + uhalf.y + off.y,
                z + off.z,
            );
            let c2 = self.push(
                Aabb::from_center_half(ucenter, uhalf),
                ROLE_CATWALK,
                upper_tint,
                false,
                120.0,
            );
            self.edge(c1, c2);
        }

        if base_y < 0.25 {
            self.overhang_sites.push(Vec3::new(x, 0.0, z));
        }
        pid
    }

    fn add_weak_wall(
        &mut self,
        center: Vec3,
        half: Vec3,
        support_id: u32,
        tint: [f32; 3],
        hazard: bool,
        hp: f32,
    ) -> u32 {
        let wid = self.push(
            Aabb::from_center_half(center, half),
            ROLE_WEAK_WALL,
            tint,
            hazard,
            hp,
        );
        self.edge(support_id, wid);
        wid
    }
}

// =========================================================================
// SECTOR 01 // INTAKE ATRIUM (r = 20.0, wall_h = 16.5, 2 levels)
// =========================================================================
fn build_sector_01_intake_atrium(
    r: f32,
    rng: &mut Rng,
) -> (FloorBuilder, [Vec3; 3], [Vec3; 2], Vec<Vec3>, Vec<Vec3>, Vec3) {
    let wall_h = 16.5;
    let mut b = FloorBuilder::new(r, wall_h);

    let alabaster = palette::ALABASTER.to_array();
    let mid = palette::CONCRETE_MID.to_array();
    let dark = palette::CONCRETE_DARK.to_array();
    let ochre = palette::CONCRETE_OCHRE.to_array();

    b.build_shell(mid, alabaster, dark, ochre, 1, 12.4);

    // Overhead brutalist skylight truss beams casting crisp diagonal shadows.
    b.push(Aabb::new(Vec3::new(-r, wall_h - 1.2, -r * 0.52), Vec3::new(r, wall_h, -r * 0.52 + 1.8)), ROLE_OUTER_WALL, dark, false, 9999.0);
    b.push(Aabb::new(Vec3::new(-r, wall_h - 1.2, r * 0.52 - 1.8), Vec3::new(r, wall_h, r * 0.52)), ROLE_OUTER_WALL, dark, false, 9999.0);
    b.push(Aabb::new(Vec3::new(-r * 0.52, wall_h - 1.0, -r), Vec3::new(-r * 0.52 + 1.8, wall_h + 0.3, r)), ROLE_OUTER_WALL, dark, false, 9999.0);
    b.push(Aabb::new(Vec3::new(r * 0.52 - 1.8, wall_h - 1.0, -r), Vec3::new(r * 0.52, wall_h + 0.3, r)), ROLE_OUTER_WALL, dark, false, 9999.0);

    // 4 Corner Bastions (y = 4.2m) with smooth 8-step stairs (rise = 0.525m, tread = 0.85m).
    let deck_y = 4.2;
    let deck_t = 0.65;
    let c_off = r - 5.4; // 14.6 at r = 20.0 -> spans [10.4, 18.8]
    let corners = [(1.0f32, 1.0f32), (-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0)];
    for &(sx, sz) in &corners {
        let cx = sx * c_off;
        let cz = sz * c_off;
        b.push(
            Aabb::from_center_half(Vec3::new(cx, deck_y - deck_t * 0.5, cz), Vec3::new(4.2, deck_t * 0.5, 4.2)),
            ROLE_FOUNDATION,
            alabaster,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(
                Vec3::new(cx + sx * 2.2, (deck_y - deck_t) * 0.5, cz + sz * 2.2),
                Vec3::new(1.1, (deck_y - deck_t) * 0.5, 1.1),
            ),
            ROLE_LOAD_PILLAR,
            dark,
            false,
            9999.0,
        );
        // Smooth stepped stairs climbing outward along X from |x| = c_off - 4.2 - 6.8 to c_off - 4.2
        let run = 8.0 * 0.85;
        let start_x = sx * (c_off - 4.2 - run);
        b.add_staircase(start_x, cz, sx, 0.0, 0.0, deck_y, 2.8, 8, 0.85, true, mid);
        b.elevated_deck_spots.push(Vec3::new(cx - sx * 0.6, deck_y + 0.05, cz - sz * 0.6));
    }

    // 6 Destructible Weak Pillars with Overhead Hanging Slabs.
    let pillar_sites = [
        (8.4 + rng.range_f32(-0.9, 0.9), 4.0 + rng.range_f32(-0.9, 0.9)),
        (-8.4 + rng.range_f32(-0.9, 0.9), -4.0 + rng.range_f32(-0.9, 0.9)),
        (4.6 + rng.range_f32(-0.9, 0.9), -9.0 + rng.range_f32(-0.8, 0.8)),
        (-4.6 + rng.range_f32(-0.9, 0.9), 9.0 + rng.range_f32(-0.8, 0.8)),
        (12.2 + rng.range_f32(-0.6, 0.6), -5.8 + rng.range_f32(-0.6, 0.6)),
        (-12.2 + rng.range_f32(-0.6, 0.6), 5.8 + rng.range_f32(-0.6, 0.6)),
    ];
    let floor_id = b.floor_id;
    for (idx, &(px, pz)) in pillar_sites.iter().enumerate() {
        let ph = 6.2 + ((idx % 2) as f32) * 1.2;
        let sign = if px >= 0.0 { 1.0 } else { -1.0 };
        b.add_weak_pillar_trap(
            px,
            pz,
            0.0,
            ph,
            floor_id,
            Vec3::new(2.7, 0.55, 1.95),
            ochre,
            alabaster,
            mid,
            Some((Vec3::new(sign * 1.25, 0.0, -0.75 * sign), Vec3::new(1.45, 0.45, 1.35))),
            72.0,
        );
        if idx % 2 == 0 {
            let dir = if px >= 0.0 { 1.0 } else { -1.0 };
            let z_nudge = if pz >= 0.0 { 0.8 } else { -0.2 };
            b.add_weak_wall(
                Vec3::new(px + dir * 2.5, 1.15, pz + z_nudge),
                Vec3::new(1.35, 1.15, 0.45),
                floor_id,
                alabaster,
                true,
                55.0,
            );
        }
    }

    // Flanking low concrete cover barriers (keeps grand central sightlines wide open).
    for &(cx, cz) in &[
        (4.8f32, 10.6f32), (-4.8, 10.6), (4.8, -10.6), (-4.8, -10.6),
        (11.4, 0.0), (-11.4, 0.0),
    ] {
        let (sx, sz) = if cz.abs() < 1.0 { (0.55, 2.4) } else { (1.9, 0.55) };
        b.add_weak_wall(
            Vec3::new(cx, 1.05, cz),
            Vec3::new(sx, 1.05, sz),
            floor_id,
            mid,
            false,
            60.0,
        );
    }

    let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let relays = [
        Vec3::new(side * (r - 5.4), 1.65, -side * 1.2),
        Vec3::new(c_off, deck_y + 1.45, c_off),
        Vec3::new(-c_off, deck_y + 1.45, -c_off),
    ];

    let player_spawns = [
        Vec3::new(0.0, 0.05, r - 4.8),
        Vec3::new(0.0, 0.05, -(r - 4.8)),
    ];

    let barrels = vec![
        Vec3::new(7.4, 0.75, 1.2),
        Vec3::new(-7.4, 0.75, -1.2),
        Vec3::new(2.2, 0.75, -8.5),
        Vec3::new(-2.2, 0.75, 8.5),
    ];

    let rubble = vec![
        Vec3::new(3.4, 0.45, 12.0), Vec3::new(-3.4, 0.45, 12.0),
        Vec3::new(5.8, 0.45, 6.2),  Vec3::new(-6.0, 0.45, 5.8),
        Vec3::new(6.8, 0.45, -5.5), Vec3::new(-6.8, 0.45, -5.8),
        Vec3::new(13.8, 0.45, 2.4), Vec3::new(-13.8, 0.45, -2.4),
        Vec3::new(3.4, 0.45, -12.0), Vec3::new(-3.4, 0.45, -12.0),
    ];

    let skylight_dir = Vec3::new(0.42, 0.84, 0.34).normalized();
    (b, relays, player_spawns, barrels, rubble, skylight_dir)
}

// =========================================================================
// SECTOR 02 // TURBINE CORRIDORS (r = 25.0..26.0, wall_h = 19.0, 2-3 levels)
// =========================================================================
fn build_sector_02_turbine_corridors(
    r: f32,
    rng: &mut Rng,
) -> (FloorBuilder, [Vec3; 3], [Vec3; 2], Vec<Vec3>, Vec<Vec3>, Vec3) {
    let wall_h = 19.0;
    let mut b = FloorBuilder::new(r, wall_h);

    let slate_light = palette::ALABASTER.lerp(palette::SLATE_HAZE, 0.32).to_array();
    let slate_mid = palette::CONCRETE_MID.lerp(palette::SLATE_HAZE, 0.28).to_array();
    let steel = palette::STEEL.to_array();
    let ochre = palette::CONCRETE_OCHRE.to_array();

    b.build_shell(slate_mid, slate_light, steel, ochre, 2, 13.5);
    let floor_id = b.floor_id;

    // Overhead turbine clerestory roof trusses.
    for z_frac in [-0.56f32, -0.18, 0.18, 0.56] {
        let zc = z_frac * r;
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, wall_h - 0.85, zc), Vec3::new(r, 0.85, 0.95)),
            ROLE_OUTER_WALL,
            steel,
            false,
            9999.0,
        );
    }

    // Twin Monumental Slotted Bulkhead Walls along x = ±8.5 dividing West & East Turbine Halls
    // from the central elevator nave, with wide central portals (z in [-4.5, 4.5]) + 2 weak breach walls!
    let bh_x = 8.5f32;
    for &side in &[-1.0f32, 1.0f32] {
        let x = side * bh_x;
        // Inner and outer slotted bulkhead piers (leaving z in [-4.5, 4.5] and z = ±8.4 open portals)
        for &(z0, z1) in &[(-12.8f32, -10.4f32), (-6.4, -4.5), (4.5, 6.4), (10.4, 12.8)] {
            b.push(
                Aabb::new(Vec3::new(x - 0.65, 0.0, z0), Vec3::new(x + 0.65, 11.2, z1)),
                ROLE_LOAD_PILLAR,
                slate_light,
                false,
                9999.0,
            );
        }
        // High slotted bulkhead crown lintel spanning above the portals (y = 8.6..11.2)
        b.push(
            Aabb::new(Vec3::new(x - 0.72, 8.8, -12.8), Vec3::new(x + 0.72, 11.2, 12.8)),
            ROLE_LOAD_PILLAR,
            steel,
            true,
            9999.0,
        );
        // 2 Monumental Destructible Weak Breach Walls sealing diagonal bulkhead bays!
        let breach_z = side * 8.4; // (+8.5, +8.4) and (-8.5, -8.4)
        b.add_weak_wall(
            Vec3::new(x, 2.0, breach_z),
            Vec3::new(0.55, 2.0, 1.95),
            floor_id,
            ochre,
            true,
            74.0,
        );
    }

    // North & South Elevated Turbine Galleries (y = 4.6m) + West & East Connecting Side Gantries.
    let deck_y = 4.6;
    let deck_t = 0.65;
    let gal_in = r - 6.0; // 19.0 on r=25, 20.0 on r=26
    let gal_out = r - 1.3;
    let gan_in = r - 5.2; // 19.8 on r=25, 20.8 on r=26
    let gan_out = r - 1.5;

    for &sz in &[-1.0f32, 1.0f32] {
        let zmin = if sz > 0.0 { gal_in } else { -gal_out };
        let zmax = if sz > 0.0 { gal_out } else { -gal_in };
        b.push(
            Aabb::new(Vec3::new(-gan_out, deck_y - deck_t, zmin), Vec3::new(gan_out, deck_y, zmax)),
            ROLE_FOUNDATION,
            slate_light,
            false,
            9999.0,
        );
        // Gallery support piers (well clear of central entrance x in [-6, 6])
        for &px in &[-16.0f32, -8.5, 8.5, 16.0] {
            b.push(
                Aabb::from_center_half(
                    Vec3::new(px, (deck_y - deck_t) * 0.5, sz * (gal_in + 1.0)),
                    Vec3::new(0.75, (deck_y - deck_t) * 0.5, 0.75),
                ),
                ROLE_LOAD_PILLAR,
                steel,
                false,
                9999.0,
            );
        }
        b.elevated_deck_spots.push(Vec3::new(0.0, deck_y + 0.05, sz * (gal_in + 2.2)));
        b.elevated_deck_spots.push(Vec3::new(sz * 13.5, deck_y + 0.05, sz * (gal_in + 2.2)));
    }

    // West & East Side Gantries connecting North & South Galleries (y = 4.6m).
    for &sx in &[-1.0f32, 1.0f32] {
        let xmin = if sx > 0.0 { gan_in } else { -gan_out };
        let xmax = if sx > 0.0 { gan_out } else { -gan_in };
        b.push(
            Aabb::new(Vec3::new(xmin, deck_y - deck_t, -gal_in), Vec3::new(xmax, deck_y, gal_in)),
            ROLE_FOUNDATION,
            slate_mid,
            false,
            9999.0,
        );
        for &pz in &[-13.0f32, 0.0, 13.0] {
            b.push(
                Aabb::from_center_half(
                    Vec3::new(sx * (gan_in + 1.1), (deck_y - deck_t) * 0.5, pz),
                    Vec3::new(0.70, (deck_y - deck_t) * 0.5, 0.70),
                ),
                ROLE_LOAD_PILLAR,
                steel,
                false,
                9999.0,
            );
        }
        b.elevated_deck_spots.push(Vec3::new(sx * (gan_in + 1.8), deck_y + 0.05, 0.0));
    }

    // Upper Cross-Beam Bridges spanning BOTH turbine halls & nave at y = 7.4m (z = ±9.8).
    let upper_y = 7.4;
    let upper_t = 0.65;
    let bridge_z = 9.8f32;
    for &sz in &[-1.0f32, 1.0f32] {
        let zc = sz * bridge_z;
        b.push(
            Aabb::from_center_half(
                Vec3::new(0.0, upper_y - upper_t * 0.5, zc),
                Vec3::new(gan_out, upper_t * 0.5, 1.65),
            ),
            ROLE_FOUNDATION,
            ochre,
            true,
            9999.0,
        );
        // Support columns on side gantry outer rims (clean beneath)
        for &sx in &[-1.0f32, 1.0f32] {
            b.push(
                Aabb::from_center_half(
                    Vec3::new(sx * (gan_out - 0.8), (upper_y - upper_t) * 0.5, zc),
                    Vec3::new(0.75, (upper_y - upper_t) * 0.5, 0.75),
                ),
                ROLE_LOAD_PILLAR,
                steel,
                false,
                9999.0,
            );
        }
        b.elevated_deck_spots.push(Vec3::new(0.0, upper_y + 0.05, zc));
    }

    // 4 Ground-to-Gallery Stepped Stairs (0.0 -> 4.6m, 9 steps, rise = 0.511m, tread = 0.82m, run = 7.38m).
    // Positioned at x = ±5.0 inside the central nave (leaves x in [-3.7, 3.7] grand entry lane clear!).
    let run_g = 9.0 * 0.82;
    for &sz in &[-1.0f32, 1.0f32] {
        for &sx in &[-1.0f32, 1.0f32] {
            let start_z = sz * (gal_in - run_g);
            b.add_staircase(sx * 5.0, start_z, 0.0, sz, 0.0, deck_y, 2.6, 9, 0.82, true, slate_mid);
        }
    }

    // 4 Mid-to-Upper Stepped Stairs (4.6 -> 7.4m, 6 steps, rise = 0.467m, tread = 0.85m, run = 5.10m).
    // Running cleanly along the West & East side gantries into the y = 7.4m Cross-Beam Bridges!
    let run_u = 6.0 * 0.85;
    let gan_mid_x = (gan_in + gan_out) * 0.5;
    for &sx in &[-1.0f32, 1.0f32] {
        for &sz in &[-1.0f32, 1.0f32] {
            let start_z = sz * (bridge_z + 1.65 + run_u);
            b.add_staircase(
                sx * gan_mid_x,
                start_z,
                0.0,
                -sz,
                deck_y,
                upper_y,
                2.6,
                6,
                0.85,
                false,
                slate_light,
            );
        }
    }

    // 8 Weak Structural Columns Supporting Heavy Overhead Turbine Baffles (4 West hall, 4 East hall).
    let tx = (bh_x + 0.65 + gan_in) * 0.5; // ~14.45 on r=25, ~14.95 on r=26
    let turbine_sites = [
        (tx, 4.4, true),
        (tx, -4.4, true),
        (-tx, 4.4, true),
        (-tx, -4.4, true),
        (tx, 15.0, false),
        (tx, -15.0, false),
        (-tx, 15.0, false),
        (-tx, -15.0, false),
    ];
    for (idx, &(bx, bz, double_baffle)) in turbine_sites.iter().enumerate() {
        let px = bx + rng.range_f32(-0.45, 0.45);
        let pz = bz + rng.range_f32(-0.45, 0.45);
        let ph = if double_baffle { 6.4 } else { 6.0 };
        let upper = if double_baffle {
            let sign = if idx % 2 == 0 { 1.0 } else { -1.0 };
            Some((Vec3::new(0.0, 0.0, sign * 0.75), Vec3::new(1.85, 0.45, 1.25)))
        } else {
            None
        };
        b.add_weak_pillar_trap(
            px,
            pz,
            0.0,
            ph,
            floor_id,
            Vec3::new(2.55, 0.55, 1.90),
            ochre,
            slate_light,
            slate_mid,
            upper,
            76.0,
        );
    }

    // 6 Tactical Low Turbine Cover Barriers.
    for &(cx, cz, along_z) in &[
        (4.5f32, 6.2f32, false),
        (-4.5, 6.2, false),
        (4.5, -6.2, false),
        (-4.5, -6.2, false),
        (tx, 0.0, true),
        (-tx, 0.0, true),
    ] {
        let half = if along_z {
            Vec3::new(0.55, 1.05, 2.0)
        } else {
            Vec3::new(1.75, 1.05, 0.52)
        };
        b.add_weak_wall(Vec3::new(cx, 1.05, cz), half, floor_id, slate_mid, false, 62.0);
    }

    let side = if rng.chance(0.5) { -1.0 } else { 1.0 };
    let relays = [
        Vec3::new(side * (tx - 2.3), 1.65, 0.0),                  // Ground turbine hall
        Vec3::new(0.0, deck_y + 1.45, -(gal_in + 2.2)),           // North elevated gallery
        Vec3::new(-side * 10.5, upper_y + 1.45, bridge_z),        // Upper South cross-beam bridge
    ];

    let player_spawns = [
        Vec3::new(0.0, 0.05, gal_in - 2.2),
        Vec3::new(0.0, 0.05, -(gal_in - 2.2)),
    ];

    let barrels = vec![
        Vec3::new(11.4, 0.75, 8.4),
        Vec3::new(-11.4, 0.75, -8.4),
        Vec3::new(11.4, 0.75, -3.2),
        Vec3::new(-11.4, 0.75, 3.2),
        Vec3::new(5.8, 0.75, -1.8),
        Vec3::new(-5.8, 0.75, 1.8),
    ];

    let rubble = vec![
        Vec3::new(2.2, 0.45, gal_in - 5.2),   Vec3::new(-2.2, 0.45, gal_in - 5.2),
        Vec3::new(3.6, 0.45, 9.2),            Vec3::new(-3.6, 0.45, 9.2),
        Vec3::new(12.2, 0.45, 1.8),           Vec3::new(-12.2, 0.45, -1.8),
        Vec3::new(14.0, 0.45, -9.8),          Vec3::new(-14.0, 0.45, 9.8),
        Vec3::new(3.6, 0.45, -9.2),           Vec3::new(-3.6, 0.45, -9.2),
        Vec3::new(16.6, 0.45, 12.4),          Vec3::new(-16.6, 0.45, -12.4),
    ];

    let skylight_dir = Vec3::new(-0.36, 0.82, 0.44).normalized();
    (b, relays, player_spawns, barrels, rubble, skylight_dir)
}

// =========================================================================
// SECTOR 03 // CRUCIBLE FOUNDRY (r = 28.5..29.5, wall_h = 22.5, 3 levels)
// =========================================================================
fn build_sector_03_crucible_foundry(
    r: f32,
    rng: &mut Rng,
) -> (FloorBuilder, [Vec3; 3], [Vec3; 2], Vec<Vec3>, Vec<Vec3>, Vec3) {
    let wall_h = 22.5;
    let mut b = FloorBuilder::new(r, wall_h);

    let furnace_light = palette::ALABASTER.lerp(palette::CONCRETE_OCHRE, 0.36).to_array();
    let ochre = palette::CONCRETE_OCHRE.to_array();
    let foundry_dark = palette::CONCRETE_DARK.lerp(palette::CONCRETE_OCHRE, 0.14).to_array();
    let furnace_trim = palette::CONCRETE_OCHRE.lerp(palette::BRASS, 0.16).to_array();

    b.build_shell(ochre, furnace_light, foundry_dark, furnace_trim, 2, 14.5);
    let floor_id = b.floor_id;

    // Overhead concentric crucible skylight trusses.
    for s in [-1.0f32, 1.0f32] {
        let off = s * (r * 0.46);
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, wall_h - 0.9, off), Vec3::new(r, 0.9, 1.1)),
            ROLE_OUTER_WALL,
            foundry_dark,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(off, wall_h - 0.9, 0.0), Vec3::new(1.1, 0.9, r)),
            ROLE_OUTER_WALL,
            foundry_dark,
            false,
            9999.0,
        );
    }

    // 1. Inner Octagonal-Feel Reactor Column Ring around shaft (r ~ 10.6m, at 22.5 + k*45 deg
    //    so all 4 cardinal N/S/E/W sightlines through the shaft stay completely unobstructed!).
    let ring_r = 10.6f32;
    let ring_h = 11.4f32;
    for k in 0..8 {
        let ang = (k as f32) * std::f32::consts::FRAC_PI_4 + std::f32::consts::FRAC_PI_8;
        let px = ang.cos() * ring_r;
        let pz = ang.sin() * ring_r;
        b.push(
            Aabb::from_center_half(
                Vec3::new(px, ring_h * 0.5, pz),
                Vec3::new(0.75, ring_h * 0.5, 0.75),
            ),
            ROLE_LOAD_PILLAR,
            foundry_dark,
            true,
            9999.0,
        );
    }
    // High crucible halo lintels uniting the inner column ring overhead (y = 10.6..12.0, clear of shaft!).
    for &s in &[-1.0f32, 1.0f32] {
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, 11.3, s * 9.8), Vec3::new(6.8, 0.7, 0.85)),
            ROLE_LOAD_PILLAR,
            furnace_trim,
            true,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(s * 9.8, 11.3, 0.0), Vec3::new(0.85, 0.7, 6.8)),
            ROLE_LOAD_PILLAR,
            furnace_trim,
            true,
            9999.0,
        );
    }

    // 2. Mid-Level Perimeter Terrace Ring (y = 4.4m, spanning [r - 6.6, r - 1.2]).
    let mid_y = 4.4;
    let mid_t = 0.65;
    let t_in = r - 6.6;  // 22.9 on r=29.5, 21.9 on r=28.5
    let t_out = r - 1.2;

    for &sz in &[-1.0f32, 1.0f32] {
        let zmin = if sz > 0.0 { t_in } else { -t_out };
        let zmax = if sz > 0.0 { t_out } else { -t_in };
        b.push(
            Aabb::new(Vec3::new(-t_out, mid_y - mid_t, zmin), Vec3::new(t_out, mid_y, zmax)),
            ROLE_FOUNDATION,
            furnace_light,
            false,
            9999.0,
        );
        for &px in &[-12.0f32, 0.0, 12.0] {
            b.push(
                Aabb::from_center_half(
                    Vec3::new(px, (mid_y - mid_t) * 0.5, sz * (t_in + 0.85)),
                    Vec3::new(0.80, (mid_y - mid_t) * 0.5, 0.80),
                ),
                ROLE_LOAD_PILLAR,
                foundry_dark,
                false,
                9999.0,
            );
        }
        b.elevated_deck_spots.push(Vec3::new(0.0, mid_y + 0.05, sz * (t_in + 2.6)));
    }
    for &sx in &[-1.0f32, 1.0f32] {
        let xmin = if sx > 0.0 { t_in } else { -t_out };
        let xmax = if sx > 0.0 { t_out } else { -t_in };
        b.push(
            Aabb::new(Vec3::new(xmin, mid_y - mid_t, -t_in), Vec3::new(xmax, mid_y, t_in)),
            ROLE_FOUNDATION,
            furnace_light,
            false,
            9999.0,
        );
        for &pz in &[-12.0f32, 12.0] {
            b.push(
                Aabb::from_center_half(
                    Vec3::new(sx * (t_in + 0.85), (mid_y - mid_t) * 0.5, pz),
                    Vec3::new(0.80, (mid_y - mid_t) * 0.5, 0.80),
                ),
                ROLE_LOAD_PILLAR,
                foundry_dark,
                false,
                9999.0,
            );
        }
        b.elevated_deck_spots.push(Vec3::new(sx * (t_in + 2.6), mid_y + 0.05, 0.0));
    }

    // 4 Cardinal Stepped Stair Ramps ascending from Ground (0.0) -> Mid Terrace (4.4m).
    // 9 steps, rise = 0.489m, tread = 0.85m, run = 7.65m, width = 3.2m.
    // N/S stairs offset to x = ±5.8 so the central South/North grand approaches remain wide open!
    let run_mid = 9.0 * 0.85;
    b.add_staircase(t_in - run_mid, 0.0, 1.0, 0.0, 0.0, mid_y, 3.2, 9, 0.85, true, ochre);
    b.add_staircase(-(t_in - run_mid), 0.0, -1.0, 0.0, 0.0, mid_y, 3.2, 9, 0.85, true, ochre);
    b.add_staircase(5.8, t_in - run_mid, 0.0, 1.0, 0.0, mid_y, 3.2, 9, 0.85, true, ochre);
    b.add_staircase(-5.8, -(t_in - run_mid), 0.0, -1.0, 0.0, mid_y, 3.2, 9, 0.85, true, ochre);

    // 3. 4 Suspended Upper Foundry Crucibles (y = 8.4m) + Cross-Spanning Concrete Sky-Bridges!
    let high_y = 8.4;
    let high_t = 0.70;
    let cruc_c = r - 8.8; // 20.7 on r=29.5, 19.7 on r=28.5; half = 4.4 -> [r-13.2, r-4.4]
    let cruc_h = 4.4;
    let cruc_in = cruc_c - cruc_h; // r - 13.2 (16.3 on r=29.5, 15.3 on r=28.5)

    for &(sx, sz) in &[(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let cx = sx * cruc_c;
        let cz = sz * cruc_c;
        b.push(
            Aabb::from_center_half(
                Vec3::new(cx, high_y - high_t * 0.5, cz),
                Vec3::new(cruc_h, high_t * 0.5, cruc_h),
            ),
            ROLE_FOUNDATION,
            furnace_trim,
            true,
            9999.0,
        );
        // Twin monumental corner piers grounding each upper crucible down to floor
        b.push(
            Aabb::from_center_half(
                Vec3::new(cx + sx * 3.1, (high_y - high_t) * 0.5, cz + sz * 3.1),
                Vec3::new(0.95, (high_y - high_t) * 0.5, 0.95),
            ),
            ROLE_LOAD_PILLAR,
            foundry_dark,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(
                Vec3::new(cx - sx * 3.1, (high_y - high_t) * 0.5, cz + sz * 3.1),
                Vec3::new(0.85, (high_y - high_t) * 0.5, 0.85),
            ),
            ROLE_LOAD_PILLAR,
            foundry_dark,
            false,
            9999.0,
        );
        // Mid-to-Upper Stepped Stair along perimeter terrace (4.4m -> 8.4m, 8 steps, rise = 0.50m, tread = 0.85m, run = 6.8m)
        let run_hi = 8.0 * 0.85;
        let start_x = sx * (cruc_in - run_hi);
        let stair_z = sz * (r - 5.4);
        b.add_staircase(start_x, stair_z, sx, 0.0, mid_y, high_y, 2.4, 8, 0.85, false, furnace_light);
        b.elevated_deck_spots.push(Vec3::new(cx, high_y + 0.05, cz));
    }

    // 4 Dramatic Cross-Spanning Upper Sky-Bridges connecting the 4 Crucibles at y = 8.4m.
    for &s in &[-1.0f32, 1.0f32] {
        b.push(
            Aabb::from_center_half(
                Vec3::new(0.0, high_y - high_t * 0.5, s * cruc_c),
                Vec3::new(cruc_in, high_t * 0.5, 1.55),
            ),
            ROLE_FOUNDATION,
            ochre,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(
                Vec3::new(s * cruc_c, high_y - high_t * 0.5, 0.0),
                Vec3::new(1.55, high_t * 0.5, cruc_in),
            ),
            ROLE_FOUNDATION,
            ochre,
            false,
            9999.0,
        );
    }

    // 4. 10 Weak Foundry Pillars Holding Layered Double-Deck Hanging Concrete Slabs (Cascade Collapse!).
    let mid_r = (ring_r + t_in) * 0.5; // ~16.75 on r=29.5, ~16.25 on r=28.5
    let diag = (cruc_in - 3.6).max(11.4); // 11.7..12.7 -> totally clear of crucibles & inner ring!
    let foundry_traps = [
        (diag, diag),
        (-diag, diag),
        (diag, -diag),
        (-diag, -diag),
        (mid_r, 6.2),
        (mid_r, -6.2),
        (-mid_r, 6.2),
        (-mid_r, -6.2),
        (-6.8, mid_r - 0.6), // Mirror of South ground stair (+5.8)
        (6.8, -(mid_r - 0.6)), // Mirror of North ground stair (-5.8)
    ];
    for (idx, &(bx, bz)) in foundry_traps.iter().enumerate() {
        let px = bx + rng.range_f32(-0.45, 0.45);
        let pz = bz + rng.range_f32(-0.45, 0.45);
        let ph = 6.2 + ((idx % 3) as f32) * 0.6;
        let sign = if idx % 2 == 0 { 1.0 } else { -1.0 };
        b.add_weak_pillar_trap(
            px,
            pz,
            0.0,
            ph,
            floor_id,
            Vec3::new(2.55, 0.55, 1.95),
            furnace_trim,
            furnace_light,
            ochre,
            Some((Vec3::new(sign * 1.1, 0.0, -sign * 0.8), Vec3::new(1.65, 0.45, 1.45))),
            78.0,
        );
    }

    // 8 Foundry Tactical Low Cover Walls.
    for &(cx, cz, along_z) in &[
        (13.2f32, 3.8f32, true),
        (-13.2, -3.8, true),
        (3.8, 13.6, false),
        (-3.8, -13.6, false),
        (18.6, 0.0, true),
        (-18.6, 0.0, true),
        (0.0, 14.2, false),
        (0.0, -14.2, false),
    ] {
        // Keep central South approach open (skip (0, 14.2) blocking lane, shift slightly off-axis)
        let (x, z) = if cx.abs() < 0.1 && cz.abs() > 10.0 {
            (if cz > 0.0 { -3.4 } else { 3.4 }, cz)
        } else {
            (cx, cz)
        };
        let half = if along_z {
            Vec3::new(0.55, 1.1, 2.0)
        } else {
            Vec3::new(2.0, 1.1, 0.55)
        };
        b.add_weak_wall(Vec3::new(x, 1.1, z), half, floor_id, ochre, false, 64.0);
    }

    let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let relays = [
        Vec3::new(side * 12.8, 1.65, -side * 3.0),               // Ground foundry bay
        Vec3::new(0.0, mid_y + 1.45, -(t_in + 2.6)),             // North mid terrace
        Vec3::new(side * cruc_c, high_y + 1.45, side * cruc_c),  // Upper foundry crucible
    ];

    let player_spawns = [
        Vec3::new(0.0, 0.05, t_in - 2.4),
        Vec3::new(0.0, 0.05, -(t_in - 2.4)),
    ];

    let barrels = vec![
        Vec3::new(11.6, 0.75, 8.2),
        Vec3::new(-11.6, 0.75, -8.2),
        Vec3::new(11.6, 0.75, -8.2),
        Vec3::new(-11.6, 0.75, 8.2),
        Vec3::new(14.5, 0.75, -3.2),
        Vec3::new(-14.5, 0.75, 3.2),
    ];

    let rubble = vec![
        Vec3::new(2.6, 0.45, t_in - 5.2),   Vec3::new(-2.6, 0.45, t_in - 5.2),
        Vec3::new(6.8, 0.45, 7.2),          Vec3::new(-6.8, 0.45, 7.2),
        Vec3::new(6.8, 0.45, -7.2),         Vec3::new(-6.8, 0.45, -7.2),
        Vec3::new(14.8, 0.45, 2.8),         Vec3::new(-14.8, 0.45, -2.8),
        Vec3::new(18.5, 0.45, -10.5),       Vec3::new(-18.5, 0.45, 10.5),
        Vec3::new(2.6, 0.45, -(t_in - 5.2)), Vec3::new(-2.6, 0.45, -(t_in - 5.2)),
        Vec3::new(0.0, 0.45, 7.6),          Vec3::new(0.0, 0.45, -7.6),
    ];

    let skylight_dir = Vec3::new(0.50, 0.76, -0.40).normalized();
    (b, relays, player_spawns, barrels, rubble, skylight_dir)
}

// =========================================================================
// SECTOR 04 // MONOLITH LABYRINTH (r = 30.0..34.0, wall_h = 25.5, 3-4 levels)
// =========================================================================
fn build_sector_04_monolith_labyrinth(
    r: f32,
    rng: &mut Rng,
) -> (FloorBuilder, [Vec3; 3], [Vec3; 2], Vec<Vec3>, Vec<Vec3>, Vec3) {
    let wall_h = 25.5;
    let mut b = FloorBuilder::new(r, wall_h);

    let lab_slate = palette::CONCRETE_MID.lerp(palette::SLATE_HAZE, 0.36).to_array();
    let lab_dark = palette::STEEL.lerp(palette::CONCRETE_DARK, 0.42).to_array();
    let lab_light = palette::SLATE_HAZE.lerp(palette::ALABASTER, 0.42).to_array();
    let lab_hazard = palette::CONCRETE_DARK.lerp(palette::VERMILION, 0.14).to_array();

    b.build_shell(lab_slate, lab_light, lab_dark, lab_hazard, 2, 16.0);
    let floor_id = b.floor_id;

    // Asymmetric moody brutalist overhead skylight ribs.
    for &(off, along_x) in &[
        (-r * 0.56, true),
        (r * 0.56, true),
        (-r * 0.34, false),
        (r * 0.34, false),
        (0.0, true), // Offset away from shaft? Wait: y = wall_h - 1.0 = 24.5 > 14.0, still keep clear of shaft!
    ] {
        if off.abs() < 3.5 {
            continue;
        }
        let bounds = if along_x {
            Aabb::from_center_half(Vec3::new(0.0, wall_h - 1.0, off), Vec3::new(r, 1.0, 1.15))
        } else {
            Aabb::from_center_half(Vec3::new(off, wall_h - 1.0, 0.0), Vec3::new(1.15, 1.0, r))
        };
        b.push(bounds, ROLE_OUTER_WALL, lab_dark, false, 9999.0);
    }

    // 1. 4 Monumental Stepped Concrete Monolith Towers in the 4 Quadrants!
    //    Varied heights: SE = 4.5m, SW = 4.5m/6.5m, NE = 4.5m/8.8m, NW = 4.5m/6.5m/8.8m/10.2m.
    //    All 4 towers feature open ground-floor vaulted archways supported by 4 corner monolith piers!
    let td = r * 0.56; // 16.8 on r=30, 19.04 on r=34
    let tw = (r * 0.155).clamp(4.4, 5.4); // 4.65 on r=30, 5.27 on r=34
    let t_in = td - tw;  // 12.15 on r=30, 13.77 on r=34
    let t_out = td + tw; // 21.45 on r=30, 24.31 on r=34

    let h1 = 4.5f32;
    let h2 = 6.5f32;
    let h3 = 8.8f32;
    let h4 = 10.2f32;
    let dt = 0.65f32;

    // Helper: 4 corner monolith piers creating wide vaulted pass-through archways underneath each tower.
    let add_tower_piers = |b: &mut FloorBuilder, tx: f32, tz: f32, ph: f32| {
        let po = tw - 0.85;
        for &(pxs, pzs) in &[(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            b.push(
                Aabb::from_center_half(
                    Vec3::new(tx + pxs * po, ph * 0.5, tz + pzs * po),
                    Vec3::new(0.85, ph * 0.5, 0.85),
                ),
                ROLE_LOAD_PILLAR,
                lab_dark,
                true,
                9999.0,
            );
        }
    };

    // --- SE TOWER (+td, +td): Tier 1 Broad Monolith Bastion (y = 4.5m) ---
    add_tower_piers(&mut b, td, td, h1 - dt);
    b.push(
        Aabb::new(Vec3::new(t_in, h1 - dt, t_in), Vec3::new(t_out, h1, t_out)),
        ROLE_FOUNDATION,
        lab_light,
        false,
        9999.0,
    );
    b.elevated_deck_spots.push(Vec3::new(td, h1 + 0.05, td));

    // --- SW TOWER (-td, +td): Tier 2 Split-Level Monolith (East half = 4.5m, West half = 6.5m) ---
    add_tower_piers(&mut b, -td, td, h1 - dt);
    // East lower deck (4.5m)
    b.push(
        Aabb::new(Vec3::new(-td - 0.1, h1 - dt, t_in), Vec3::new(-t_in, h1, t_out)),
        ROLE_FOUNDATION,
        lab_light,
        false,
        9999.0,
    );
    // West upper crown (6.5m) + twin supporting columns up from 4.5m
    b.push(
        Aabb::new(Vec3::new(-t_out, h2 - dt, t_in), Vec3::new(-td - 0.1, h2, t_out)),
        ROLE_FOUNDATION,
        lab_slate,
        true,
        9999.0,
    );
    for &pzs in &[-1.0f32, 1.0f32] {
        b.push(
            Aabb::from_center_half(
                Vec3::new(-t_out + 0.85, (h2 - dt) * 0.5, td + pzs * (tw - 0.85)),
                Vec3::new(0.85, (h2 - dt) * 0.5, 0.85),
            ),
            ROLE_LOAD_PILLAR,
            lab_dark,
            false,
            9999.0,
        );
    }
    // Switchback stair 4.5m -> 6.5m (4 steps, rise = 0.50m, tread = 0.82m, run = 3.28m)
    b.add_staircase(-td - 0.1 + 3.28, td - 0.6, -1.0, 0.0, h1, h2, 2.4, 4, 0.82, false, lab_light);
    b.elevated_deck_spots.push(Vec3::new(-td - tw * 0.5, h2 + 0.05, td));

    // --- NE TOWER (+td, -td): Tier 3 Stepped Ziggurat (South half = 4.5m, North summit = 8.8m) ---
    add_tower_piers(&mut b, td, -td, h1 - dt);
    // South lower deck (4.5m) + West stair landing tab
    b.push(
        Aabb::new(Vec3::new(t_in, h1 - dt, -td + 0.2), Vec3::new(t_out, h1, -t_in)),
        ROLE_FOUNDATION,
        lab_light,
        false,
        9999.0,
    );
    let ne_tab_in = t_in - 2.6;
    b.push(
        Aabb::new(Vec3::new(ne_tab_in, h1 - dt, -t_in - 2.4), Vec3::new(t_in, h1, -t_in + 0.6)),
        ROLE_FOUNDATION,
        lab_slate,
        false,
        9999.0,
    );
    // North high summit (8.8m) + West summit landing tab + tall corner legs
    b.push(
        Aabb::new(Vec3::new(t_in, h3 - dt, -t_out), Vec3::new(t_out, h3, -td + 0.2)),
        ROLE_FOUNDATION,
        lab_hazard,
        true,
        9999.0,
    );
    let ne_stair_end = -t_in + 0.6 - 7.2; // 9 steps * 0.80 = 7.2m -> flush with North summit!
    b.push(
        Aabb::new(Vec3::new(ne_tab_in, h3 - dt, -t_out), Vec3::new(t_in, h3, ne_stair_end)),
        ROLE_FOUNDATION,
        lab_slate,
        false,
        9999.0,
    );
    for &pxs in &[-1.0f32, 1.0f32] {
        b.push(
            Aabb::from_center_half(
                Vec3::new(td + pxs * (tw - 0.85), (h3 - dt) * 0.5, -t_out + 0.85),
                Vec3::new(0.85, (h3 - dt) * 0.5, 0.85),
            ),
            ROLE_LOAD_PILLAR,
            lab_dark,
            true,
            9999.0,
        );
    }
    // Switchback stair 4.5m -> 8.8m along West face of NE (9 steps, rise = 0.478m, tread = 0.80m, run = 7.2m)
    b.add_staircase(
        t_in - 1.3,
        -t_in + 0.6,
        0.0,
        -1.0,
        h1,
        h3,
        2.5,
        9,
        0.80,
        false,
        lab_light,
    );
    b.elevated_deck_spots.push(Vec3::new(td, h3 + 0.05, -td - tw * 0.45));

    // --- NW TOWER (-td, -td): Tier 4 Apex Monolith (4.5m / 6.5m / 8.8m / 10.2m Apex!) ---
    add_tower_piers(&mut b, -td, -td, h1 - dt);
    // SE quadrant apron (4.5m)
    b.push(
        Aabb::new(Vec3::new(-td + 0.1, h1 - dt, -td + 0.1), Vec3::new(-t_in, h1, -t_in)),
        ROLE_FOUNDATION,
        lab_light,
        false,
        9999.0,
    );
    // SW quadrant terrace (6.5m) receiving West Sky-Bridge
    b.push(
        Aabb::new(Vec3::new(-t_out, h2 - dt, -td + 0.1), Vec3::new(-td + 0.1, h2, -t_in)),
        ROLE_FOUNDATION,
        lab_slate,
        false,
        9999.0,
    );
    // NE quadrant landing (8.8m) receiving North Sky-Bridge
    b.push(
        Aabb::new(Vec3::new(-td + 0.1, h3 - dt, -t_out), Vec3::new(-t_in, h3, -td + 0.1)),
        ROLE_FOUNDATION,
        lab_slate,
        true,
        9999.0,
    );
    // NW Apex Spire Crown (10.2m) + tall monumental legs
    b.push(
        Aabb::new(Vec3::new(-t_out, h4 - dt, -t_out), Vec3::new(-td + 0.1, h4, -td + 0.1)),
        ROLE_FOUNDATION,
        lab_hazard,
        true,
        9999.0,
    );
    b.push(
        Aabb::from_center_half(
            Vec3::new(-t_out + 0.85, (h4 - dt) * 0.5, -t_out + 0.85),
            Vec3::new(0.90, (h4 - dt) * 0.5, 0.90),
        ),
        ROLE_LOAD_PILLAR,
        lab_dark,
        true,
        9999.0,
    );
    // NW 4.5m -> 6.5m stair (4 steps, rise = 0.50m, tread = 0.80m, generous landing from ground stair)
    b.add_staircase(-td + 0.1 + 3.2, -td + 1.4, -1.0, 0.0, h1, h2, 2.3, 4, 0.80, false, lab_light);
    // NW 8.8m -> 10.2m Apex stair (3 steps, rise = 0.467m, tread = 0.85m, run = 2.55m)
    b.add_staircase(-td + 0.1 + 2.55, -t_out + 1.6, -1.0, 0.0, h3, h4, 2.5, 3, 0.85, false, lab_light);
    // NW outer West stair 6.5m -> 10.2m (8 steps, rise = 0.4625m, tread = 0.82m, run = 6.56m)
    let nw_outer_x = -t_out - 1.3;
    b.push(
        Aabb::new(Vec3::new(-t_out - 2.6, h2 - dt, -t_in - 2.4), Vec3::new(-t_out, h2, -t_in)),
        ROLE_FOUNDATION,
        lab_slate,
        false,
        9999.0,
    );
    b.push(
        Aabb::new(Vec3::new(-t_out - 2.6, h4 - dt, -t_out), Vec3::new(-t_out, h4, -t_in - 6.56)),
        ROLE_FOUNDATION,
        lab_hazard,
        false,
        9999.0,
    );
    b.add_staircase(nw_outer_x, -t_in, 0.0, -1.0, h2, h4, 2.5, 8, 0.82, false, lab_light);
    b.elevated_deck_spots.push(Vec3::new(-td - tw * 0.5, h4 + 0.05, -td - tw * 0.5));

    // 2. 4 Ground-to-4.5m Stepped Stairs ascending the inner N/S faces of all 4 Monolith Towers
    //    (9 steps, rise = 0.50m, tread = 0.80m, run = 7.2m, clear of Sky-Bridges on outer strips!).
    let stair_x = t_in + 1.6;
    let run_g = 9.0 * 0.80;
    for &(sx, sz) in &[(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        b.add_staircase(
            sx * stair_x,
            sz * (t_in - run_g),
            0.0,
            sz,
            0.0,
            h1,
            2.6,
            9,
            0.80,
            true,
            lab_slate,
        );
    }

    // 3. 4 High Concrete Sky-Bridges Linking Towers Across the Courtyards (aligned to outer strips).
    let br_c = t_out - 1.55;
    // South Sky-Bridge (SE 4.5m <-> SW 4.5m)
    b.push(
        Aabb::from_center_half(Vec3::new(0.0, h1 - dt * 0.5, br_c), Vec3::new(t_in, dt * 0.5, 1.5)),
        ROLE_FOUNDATION,
        lab_light,
        false,
        9999.0,
    );
    // East Sky-Bridge (SE 4.5m <-> NE 4.5m)
    b.push(
        Aabb::from_center_half(Vec3::new(br_c, h1 - dt * 0.5, 0.0), Vec3::new(1.5, dt * 0.5, t_in)),
        ROLE_FOUNDATION,
        lab_light,
        false,
        9999.0,
    );
    // West Mid-High Sky-Bridge (SW 6.5m <-> NW 6.5m)
    b.push(
        Aabb::from_center_half(Vec3::new(-br_c, h2 - dt * 0.5, 0.0), Vec3::new(1.5, dt * 0.5, t_in)),
        ROLE_FOUNDATION,
        lab_slate,
        true,
        9999.0,
    );
    // North High Sky-Bridge (NE 8.8m West summit tab <-> NW 8.8m NE landing, 100% flush both ends!)
    b.push(
        Aabb::new(
            Vec3::new(-t_in, h3 - dt, -br_c - 1.5),
            Vec3::new(t_in - 2.5, h3, -br_c + 1.5),
        ),
        ROLE_FOUNDATION,
        lab_hazard,
        true,
        9999.0,
    );
    // Mid-span support columns beneath the East/West/North sky-bridges (clear of center avenues!)
    for &(px, pz, py) in &[
        (br_c, 4.5, h1 - dt),
        (-br_c, -4.5, h2 - dt),
        (4.5, -br_c, h3 - dt),
        (-4.5, -br_c, h3 - dt),
    ] {
        b.push(
            Aabb::from_center_half(Vec3::new(px, py * 0.5, pz), Vec3::new(0.65, py * 0.5, 0.65)),
            ROLE_LOAD_PILLAR,
            lab_dark,
            false,
            9999.0,
        );
    }

    // 4. Courtyard Gatehouses + 3 Destructible Weak Breach Partition Walls (leaving South entry open!).
    let gate_d = (r * 0.30).clamp(9.2, 10.6);
    for &(gx, gz, along_z, has_breach_wall) in &[
        (gate_d, 0.0f32, true, true),
        (-gate_d, 0.0, true, true),
        (0.0, -gate_d, false, true),
        (0.0, gate_d, false, false), // Grand South entrance arch stays open!
    ] {
        for &s in &[-1.0f32, 1.0f32] {
            let pos = if along_z {
                Vec3::new(gx, 2.75, gz + s * 2.55)
            } else {
                Vec3::new(gx + s * 2.55, 2.75, gz)
            };
            b.push(
                Aabb::from_center_half(pos, Vec3::new(0.65, 2.75, 0.65)),
                ROLE_LOAD_PILLAR,
                lab_dark,
                false,
                9999.0,
            );
        }
        let lintel_half = if along_z {
            Vec3::new(0.75, 0.65, 3.2)
        } else {
            Vec3::new(3.2, 0.65, 0.75)
        };
        b.push(
            Aabb::from_center_half(Vec3::new(gx, 5.15, gz), lintel_half),
            ROLE_LOAD_PILLAR,
            lab_hazard,
            true,
            9999.0,
        );
        if has_breach_wall {
            let w_half = if along_z {
                Vec3::new(0.48, 1.9, 1.85)
            } else {
                Vec3::new(1.85, 1.9, 0.48)
            };
            b.add_weak_wall(Vec3::new(gx, 1.9, gz), w_half, floor_id, lab_hazard, true, 70.0);
        }
    }

    // 5. 12 Weak Structural Columns Supporting Overhanging Brutalist Slab Roofs Across Courtyard Chokes!
    let inner_c = r * 0.24;     // 7.2 on r=30, 8.16 on r=34
    let outer_edge = r - 4.8;   // 25.2 on r=30, 29.2 on r=34
    let outer_lat = r * 0.16;   // 4.8 on r=30, 5.44 on r=34
    let outer_ns_x = r * 0.25;  // 7.5 on r=30, 8.5 on r=34
    let lab_traps = [
        (inner_c, inner_c, true),
        (-inner_c, inner_c, true),
        (inner_c, -inner_c, true),
        (-inner_c, -inner_c, true),
        (outer_edge, outer_lat, false),
        (outer_edge, -outer_lat, false),
        (-outer_edge, outer_lat, false),
        (-outer_edge, -outer_lat, false),
        (outer_ns_x, outer_edge, true),
        (-outer_ns_x, outer_edge, false),
        (outer_ns_x, -outer_edge, false),
        (-outer_ns_x, -outer_edge, true),
    ];
    for (idx, &(bx, bz, has_upper)) in lab_traps.iter().enumerate() {
        let px = bx + rng.range_f32(-0.35, 0.35);
        let pz = bz + rng.range_f32(-0.35, 0.35);
        let ph = 6.2 + ((idx % 3) as f32) * 0.55;
        let upper = if has_upper {
            let s = if idx % 2 == 0 { 1.0 } else { -1.0 };
            Some((Vec3::new(s * 0.9, 0.0, -s * 0.7), Vec3::new(1.45, 0.45, 1.35)))
        } else {
            None
        };
        b.add_weak_pillar_trap(
            px,
            pz,
            0.0,
            ph,
            floor_id,
            Vec3::new(2.2, 0.55, 1.95),
            lab_hazard,
            lab_light,
            lab_slate,
            upper,
            80.0,
        );
    }

    // 8 Tactical Low Cover Walls across outer lanes.
    for &(cx, cz, along_z) in &[
        (outer_edge - 0.5, 0.0f32, true),
        (-(outer_edge - 0.5), 0.0, true),
        (4.4, 15.2, false),
        (-4.4, 15.2, false),
        (4.4, -15.2, false),
        (-4.4, -15.2, false),
        (14.0, 0.0, true),
        (-14.0, 0.0, true),
    ] {
        let half = if along_z {
            Vec3::new(0.55, 1.1, 2.0)
        } else {
            Vec3::new(1.85, 1.1, 0.55)
        };
        b.add_weak_wall(Vec3::new(cx, 1.1, cz), half, floor_id, lab_slate, false, 65.0);
    }

    let relays = [
        Vec3::new(outer_edge - 1.8, 1.65, 0.0),                         // Ground East outer court
        Vec3::new(-td - tw * 0.5, h2 + 1.45, td),                       // SW Tower 6.5m Upper Deck
        Vec3::new(td, h3 + 1.45, -td - tw * 0.45),                      // NE Tower 8.8m Summit
    ];

    let player_spawns = [
        Vec3::new(0.0, 0.05, r - 4.8),
        Vec3::new(0.0, 0.05, -(r - 4.8)),
    ];

    let barrels = vec![
        Vec3::new(gate_d + 2.2, 0.75, 2.0),
        Vec3::new(-(gate_d + 2.2), 0.75, -2.0),
        Vec3::new(2.0, 0.75, -(gate_d + 2.2)),
        Vec3::new(td, 0.75, 0.0),
        Vec3::new(-td, 0.75, 0.0),
        Vec3::new(0.0, 0.75, td - 2.0),
        Vec3::new(outer_edge - 2.0, 0.75, outer_lat + 3.2),
        Vec3::new(-(outer_edge - 2.0), 0.75, -(outer_lat + 3.2)),
    ];

    let rubble = vec![
        Vec3::new(2.6, 0.45, r - 8.2),     Vec3::new(-2.6, 0.45, r - 8.2),
        Vec3::new(4.8, 0.45, 7.6),         Vec3::new(-4.8, 0.45, 7.6),
        Vec3::new(4.8, 0.45, -7.6),        Vec3::new(-4.8, 0.45, -7.6),
        Vec3::new(15.6, 0.45, 3.2),        Vec3::new(-15.6, 0.45, -3.2),
        Vec3::new(outer_edge - 2.5, 0.45, -10.0), Vec3::new(-(outer_edge - 2.5), 0.45, 10.0),
        Vec3::new(2.6, 0.45, -(r - 8.2)),  Vec3::new(-2.6, 0.45, -(r - 8.2)),
        Vec3::new(11.5, 0.45, -18.5),      Vec3::new(-11.5, 0.45, 18.5),
    ];

    let skylight_dir = Vec3::new(-0.48, 0.72, -0.50).normalized();
    (b, relays, player_spawns, barrels, rubble, skylight_dir)
}

// =========================================================================
// SECTOR 05 // ABYSSAL CITADEL (r = 38.0, wall_h = 29.0, 4 levels)
// =========================================================================
fn build_sector_05_abyssal_citadel(
    r: f32,
    rng: &mut Rng,
) -> (FloorBuilder, [Vec3; 3], [Vec3; 2], Vec<Vec3>, Vec<Vec3>, Vec3) {
    let wall_h = 29.0;
    let mut b = FloorBuilder::new(r, wall_h);

    let citadel_light = palette::CERAMIC.lerp(palette::ALABASTER, 0.45).to_array();
    let citadel_mid = palette::CONCRETE_MID.lerp(palette::STEEL, 0.24).to_array();
    let citadel_dark = palette::PIT_INDIGO.lerp(palette::CONCRETE_DARK, 0.55).to_array();
    let citadel_ochre = palette::CONCRETE_OCHRE.lerp(palette::CERAMIC, 0.24).to_array();

    b.build_shell(citadel_mid, citadel_light, citadel_dark, citadel_ochre, 2, 19.0);
    let floor_id = b.floor_id;

    // Dramatic Cathedral Skylight Roof Trusses casting monumental sun shafts down into the nave.
    for &s in &[-1.0f32, 1.0f32] {
        for &frac in &[0.32f32, 0.66f32] {
            let off = s * r * frac;
            b.push(
                Aabb::from_center_half(Vec3::new(0.0, wall_h - 1.1, off), Vec3::new(r, 1.1, 1.2)),
                ROLE_OUTER_WALL,
                citadel_dark,
                false,
                9999.0,
            );
        }
        let xoff = s * r * 0.46;
        b.push(
            Aabb::from_center_half(Vec3::new(xoff, wall_h - 1.1, 0.0), Vec3::new(1.2, 1.1, r)),
            ROLE_OUTER_WALL,
            citadel_dark,
            false,
            9999.0,
        );
    }

    // 1. Grand Central Shaft Sanctum Ringed by 8 Massive Colonnade Nave Piers (r = 9.2m).
    let nave_r = 9.2f32;
    let nave_h = 18.0f32;
    for k in 0..8 {
        let ang = (k as f32) * std::f32::consts::FRAC_PI_4 + std::f32::consts::FRAC_PI_8;
        let px = ang.cos() * nave_r;
        let pz = ang.sin() * nave_r;
        b.push(
            Aabb::from_center_half(
                Vec3::new(px, nave_h * 0.5, pz),
                Vec3::new(0.80, nave_h * 0.5, 0.80),
            ),
            ROLE_LOAD_PILLAR,
            citadel_dark,
            true,
            9999.0,
        );
    }
    // High Cathedral Clerestory Lantern Ring bridging the 8 nave piers at y = 17.6..19.2m.
    for &s in &[-1.0f32, 1.0f32] {
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, 18.4, s * 8.5), Vec3::new(6.5, 0.8, 0.9)),
            ROLE_LOAD_PILLAR,
            citadel_ochre,
            true,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(s * 8.5, 18.4, 0.0), Vec3::new(0.9, 0.8, 6.5)),
            ROLE_LOAD_PILLAR,
            citadel_ochre,
            true,
            9999.0,
        );
    }

    // 2. Inner Elevated Choir Terrace (Level 2: y = 4.6m, square ring [11.8, 16.2]).
    let choir_y = 4.6;
    let choir_t = 0.65;
    let ch_in = 11.8f32;
    let ch_out = 16.2f32;
    let mut choir_ew_ids = [0u32; 2];

    for &sz in &[-1.0f32, 1.0f32] {
        let zmin = if sz > 0.0 { ch_in } else { -ch_out };
        let zmax = if sz > 0.0 { ch_out } else { -ch_in };
        b.push(
            Aabb::new(Vec3::new(-ch_out, choir_y - choir_t, zmin), Vec3::new(ch_out, choir_y, zmax)),
            ROLE_FOUNDATION,
            citadel_light,
            false,
            9999.0,
        );
        b.elevated_deck_spots.push(Vec3::new(0.0, choir_y + 0.05, sz * 14.0));
    }
    for (idx, &sx) in [-1.0f32, 1.0f32].iter().enumerate() {
        let xmin = if sx > 0.0 { ch_in } else { -ch_out };
        let xmax = if sx > 0.0 { ch_out } else { -ch_in };
        choir_ew_ids[idx] = b.push(
            Aabb::new(Vec3::new(xmin, choir_y - choir_t, -ch_in), Vec3::new(xmax, choir_y, ch_in)),
            ROLE_FOUNDATION,
            citadel_light,
            false,
            9999.0,
        );
        b.elevated_deck_spots.push(Vec3::new(sx * 14.0, choir_y + 0.05, 0.0));
    }
    // 8 Choir support piers (keeps all 4 cardinal avenues open beneath!).
    for &(px, pz) in &[
        (14.0f32, 14.0f32), (-14.0, 14.0), (14.0, -14.0), (-14.0, -14.0),
        (14.0, 5.4), (-14.0, 5.4), (14.0, -5.4), (-14.0, -5.4),
    ] {
        b.push(
            Aabb::from_center_half(
                Vec3::new(px, (choir_y - choir_t) * 0.5, pz),
                Vec3::new(0.75, (choir_y - choir_t) * 0.5, 0.75),
            ),
            ROLE_LOAD_PILLAR,
            citadel_dark,
            false,
            9999.0,
        );
    }

    // 4 Choir Ground Stairs (0.0 -> 4.6m, 9 steps, rise = 0.511m, tread = 0.85m, run = 7.65m).
    let run_ch = 9.0 * 0.85;
    b.add_staircase(ch_out + run_ch, 0.0, -1.0, 0.0, 0.0, choir_y, 3.2, 9, 0.85, true, citadel_mid);
    b.add_staircase(-(ch_out + run_ch), 0.0, 1.0, 0.0, 0.0, choir_y, 3.2, 9, 0.85, true, citadel_mid);
    // Offset South/North ground stairs to x = ±6.5 so grand central nave approach stays wide open!
    b.add_staircase(6.5, ch_out + run_ch, 0.0, -1.0, 0.0, choir_y, 3.2, 9, 0.85, true, citadel_mid);
    b.add_staircase(-6.5, -(ch_out + run_ch), 0.0, 1.0, 0.0, choir_y, 3.2, 9, 0.85, true, citadel_mid);

    // 3. 4 Colossal Corner Citadel Bastions (Level 3: y = 8.8m) with Dual-Flight Stepped Stairs!
    let bast_y = 8.8;
    let bast_t = 0.75;
    let bast_in = 21.5f32;
    let bast_out = 33.5f32;
    let bast_c = (bast_in + bast_out) * 0.5; // 27.5
    let bast_h = (bast_out - bast_in) * 0.5; // 6.0

    let sky_y = 12.6;
    let sky_t = 0.75;
    let sky_in = 29.9f32;
    let sky_out = 33.5f32;

    for &(sx, sz) in &[(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let cx = sx * bast_c;
        let cz = sz * bast_c;
        // Colossal 12x12m bastion deck
        b.push(
            Aabb::from_center_half(
                Vec3::new(cx, bast_y - bast_t * 0.5, cz),
                Vec3::new(bast_h, bast_t * 0.5, bast_h),
            ),
            ROLE_FOUNDATION,
            citadel_ochre,
            true,
            9999.0,
        );
        // 4 Monumental corner legs leaving grand ground-floor pass-through arches beneath every bastion!
        for &(lx, lz) in &[(-4.8f32, -4.8f32), (4.8, -4.8), (-4.8, 4.8), (4.8, 4.8)] {
            b.push(
                Aabb::from_center_half(
                    Vec3::new(cx + lx, (bast_y - bast_t) * 0.5, cz + lz),
                    Vec3::new(0.95, (bast_y - bast_t) * 0.5, 0.95),
                ),
                ROLE_LOAD_PILLAR,
                citadel_dark,
                false,
                9999.0,
            );
        }
        // Choir Approach Spur (y = 4.6m) feeding Flight 1 cleanly from Choir Terrace (16.2) to z = ±25.4
        let spur_z0 = if sz > 0.0 { ch_out } else { -25.4 };
        let spur_z1 = if sz > 0.0 { 25.4 } else { -ch_out };
        let spur_x0 = if sx > 0.0 { ch_in + 0.2 } else { -ch_out };
        let spur_x1 = if sx > 0.0 { ch_out } else { -(ch_in + 0.2) };
        b.push(
            Aabb::new(Vec3::new(spur_x0, choir_y - choir_t, spur_z0), Vec3::new(spur_x1, choir_y, spur_z1)),
            ROLE_FOUNDATION,
            citadel_mid,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(
                Vec3::new(sx * 14.1, (choir_y - choir_t) * 0.5, sz * 23.8),
                Vec3::new(0.70, (choir_y - choir_t) * 0.5, 0.70),
            ),
            ROLE_LOAD_PILLAR,
            citadel_dark,
            false,
            9999.0,
        );

        // Dual-Flight Stepped Stairs:
        // Flight 1: Choir Spur (4.6m) -> Bastion (8.8m), 8 steps, rise = 0.525m, tread = 0.86m, run = 6.88m
        let run_f1 = 8.0 * 0.86;
        b.add_staircase(
            sx * (bast_in - run_f1),
            sz * 23.6,
            sx,
            0.0,
            choir_y,
            bast_y,
            2.6,
            8,
            0.86,
            false,
            citadel_light,
        );
        // Flight 2: Bastion (8.8m) -> Upper Cruciform Sky-Walk (12.6m), 8 steps, rise = 0.475m, tread = 0.86m, run = 6.88m
        let run_f2 = 8.0 * 0.86;
        b.add_staircase(
            sx * (sky_in - run_f2),
            sz * 26.8,
            sx,
            0.0,
            bast_y,
            sky_y,
            2.5,
            8,
            0.86,
            false,
            citadel_light,
        );
        b.elevated_deck_spots.push(Vec3::new(sx * 27.2, bast_y + 0.05, sz * 23.4));
    }

    // 4. Towering Upper Cruciform Sky-Walk (Level 4: y = 12.6m) with Panoramic Ground Slam Drop Ledges!
    let sky_mid = (sky_in + sky_out) * 0.5; // 31.7
    let sky_hw = (sky_out - sky_in) * 0.5;  // 1.8
    for &s in &[-1.0f32, 1.0f32] {
        // North & South Perimeter Sky-Walks
        b.push(
            Aabb::from_center_half(
                Vec3::new(0.0, sky_y - sky_t * 0.5, s * sky_mid),
                Vec3::new(sky_out, sky_t * 0.5, sky_hw),
            ),
            ROLE_FOUNDATION,
            citadel_light,
            true,
            9999.0,
        );
        // West & East Perimeter Sky-Walks
        b.push(
            Aabb::from_center_half(
                Vec3::new(s * sky_mid, sky_y - sky_t * 0.5, 0.0),
                Vec3::new(sky_hw, sky_t * 0.5, sky_in),
            ),
            ROLE_FOUNDATION,
            citadel_light,
            true,
            9999.0,
        );
        // 4 Panoramic Cruciform Ground-Slam Cantilever Overlooks jutting inward to |coord| = 15.0!
        let cant_c = (15.0 + sky_in) * 0.5;
        let cant_hl = (sky_in - 15.0) * 0.5;
        b.push(
            Aabb::from_center_half(
                Vec3::new(s * cant_c, sky_y - sky_t * 0.5, 0.0),
                Vec3::new(cant_hl, sky_t * 0.5, 1.75),
            ),
            ROLE_FOUNDATION,
            citadel_ochre,
            true,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(
                Vec3::new(0.0, sky_y - sky_t * 0.5, s * cant_c),
                Vec3::new(1.75, sky_t * 0.5, cant_hl),
            ),
            ROLE_FOUNDATION,
            citadel_ochre,
            true,
            9999.0,
        );
        // Tall perimeter sky-walk columns grounding the 12.6m ring cleanly
        for &off in &[-16.0f32, 16.0f32] {
            b.push(
                Aabb::from_center_half(
                    Vec3::new(off, (sky_y - sky_t) * 0.5, s * (sky_out - 0.75)),
                    Vec3::new(0.75, (sky_y - sky_t) * 0.5, 0.75),
                ),
                ROLE_LOAD_PILLAR,
                citadel_dark,
                false,
                9999.0,
            );
            b.push(
                Aabb::from_center_half(
                    Vec3::new(s * (sky_out - 0.75), (sky_y - sky_t) * 0.5, off),
                    Vec3::new(0.75, (sky_y - sky_t) * 0.5, 0.75),
                ),
                ROLE_LOAD_PILLAR,
                citadel_dark,
                false,
                9999.0,
            );
        }
    }

    // 5. 16 Weak Load-Bearing Citadel Pillars Supporting Multi-Tiered Cascading Roof Vaults!
    //    4 Inner Nave Vaults + 8 Outer Aisle Vaults + 4 Elevated Choir-Deck Vaults = 16 Weak Pillars!
    // (a) 4 Inner Nave Diagonal Vault Traps
    for &(bx, bz) in &[(7.6f32, 7.6f32), (-7.6, 7.6), (7.6, -7.6), (-7.6, -7.6)] {
        let px = bx + rng.range_f32(-0.35, 0.35);
        let pz = bz + rng.range_f32(-0.35, 0.35);
        let s = if px * pz > 0.0 { 1.0 } else { -1.0 };
        b.add_weak_pillar_trap(
            px,
            pz,
            0.0,
            6.8,
            floor_id,
            Vec3::new(2.2, 0.55, 2.2),
            citadel_ochre,
            citadel_light,
            citadel_mid,
            Some((Vec3::new(s * 0.85, 0.0, -s * 0.85), Vec3::new(1.4, 0.45, 1.4))),
            84.0,
        );
    }
    // (b) 8 Outer Cathedral Aisle Vault Traps
    let outer_traps = [
        (24.5f32, 9.2f32, true),
        (24.5, -9.2, false),
        (-24.5, 9.2, false),
        (-24.5, -9.2, true),
        (8.8, 26.8, true),
        (-8.8, 26.8, false),
        (8.8, -26.8, false),
        (-8.8, -26.8, true),
    ];
    for (idx, &(bx, bz, cascade)) in outer_traps.iter().enumerate() {
        let px = bx + rng.range_f32(-0.4, 0.4);
        let pz = bz + rng.range_f32(-0.4, 0.4);
        let upper = if cascade {
            let s = if idx % 2 == 0 { 1.0 } else { -1.0 };
            Some((Vec3::new(s * 0.9, 0.0, s * 0.7), Vec3::new(1.5, 0.45, 1.35)))
        } else {
            None
        };
        b.add_weak_pillar_trap(
            px,
            pz,
            0.0,
            6.6,
            floor_id,
            Vec3::new(2.3, 0.55, 2.0),
            citadel_ochre,
            citadel_light,
            citadel_mid,
            upper,
            82.0,
        );
    }
    // (c) 4 Elevated Choir-Deck Vault Traps (standing atop the West/East Choir Terrace at y = 4.6m!)
    for &(idx, sx, sz) in &[(0usize, -1.0f32, 7.6f32), (0, -1.0, -7.6), (1, 1.0, 7.6), (1, 1.0, -7.6)] {
        b.add_weak_pillar_trap(
            sx * 14.0,
            sz,
            choir_y,
            5.4,
            choir_ew_ids[idx],
            Vec3::new(2.0, 0.50, 2.0),
            citadel_ochre,
            citadel_light,
            citadel_mid,
            None,
            78.0,
        );
    }

    // 6. 3 Outer Flanking Breach Bunkers (East, West, North) with Destructible Weak Breach Gates!
    for &(bx, bz, along_z) in &[
        (34.6f32, 0.0f32, true),
        (-34.6, 0.0, true),
        (0.0, -34.6, false),
    ] {
        for &s in &[-1.0f32, 1.0f32] {
            let (c, h) = if along_z {
                (Vec3::new(bx, 2.0, bz + s * 3.1), Vec3::new(2.0, 2.0, 0.55))
            } else {
                (Vec3::new(bx + s * 3.1, 2.0, bz), Vec3::new(0.55, 2.0, 2.0))
            };
            b.push(Aabb::from_center_half(c, h), ROLE_LOAD_PILLAR, citadel_dark, false, 9999.0);
        }
        // Bunker roof lintel
        let roof_h = if along_z { Vec3::new(2.2, 0.55, 3.65) } else { Vec3::new(3.65, 0.55, 2.2) };
        b.push(
            Aabb::from_center_half(Vec3::new(bx, 4.35, bz), roof_h),
            ROLE_LOAD_PILLAR,
            citadel_ochre,
            true,
            9999.0,
        );
        // Destructible breach gate on inner face of bunker
        let (gc, gh) = if along_z {
            let dir = if bx > 0.0 { -1.0 } else { 1.0 };
            (Vec3::new(bx + dir * 1.9, 1.85, bz), Vec3::new(0.45, 1.85, 2.45))
        } else {
            (Vec3::new(bx, 1.85, bz + 1.9), Vec3::new(2.45, 1.85, 0.45))
        };
        b.add_weak_wall(gc, gh, floor_id, citadel_ochre, true, 72.0);
    }

    // 8 Tactical Low Cover Walls across outer nave & aisles.
    for &(cx, cz, along_z) in &[
        (19.5f32, 5.2f32, true),
        (19.5, -5.2, true),
        (-19.5, 5.2, true),
        (-19.5, -5.2, true),
        (4.2, 20.5, false),
        (-4.2, 20.5, false),
        (4.2, -20.5, false),
        (-4.2, -20.5, false),
    ] {
        let half = if along_z { Vec3::new(0.55, 1.1, 1.9) } else { Vec3::new(1.9, 1.1, 0.55) };
        b.add_weak_wall(Vec3::new(cx, 1.1, cz), half, floor_id, citadel_mid, false, 68.0);
    }

    let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let relays = [
        Vec3::new(0.0, 1.65, -26.5),                         // Ground North Nave Approach
        Vec3::new(side * 27.2, bast_y + 1.45, side * 23.4),  // Elevated Corner Bastion (8.8m)
        Vec3::new(-side * 17.5, sky_y + 1.45, 0.0),          // Towering Upper Cruciform Sky-Walk (12.6m)
    ];

    let player_spawns = [
        Vec3::new(0.0, 0.05, r - 5.5),
        Vec3::new(0.0, 0.05, -(r - 7.5)),
    ];

    // Explosive barrel depots inside/around breach bunkers and cathedral combat lanes.
    let barrels = vec![
        Vec3::new(34.8, 0.75, 1.0),
        Vec3::new(-34.8, 0.75, -1.0),
        Vec3::new(1.0, 0.75, -34.8),
        Vec3::new(18.0, 0.75, 10.5),
        Vec3::new(-18.0, 0.75, -10.5),
        Vec3::new(9.5, 0.75, -18.5),
        Vec3::new(-9.5, 0.75, 18.5),
        Vec3::new(26.5, 0.75, -1.5),
    ];

    let rubble = vec![
        Vec3::new(2.8, 0.45, r - 9.0),     Vec3::new(-2.8, 0.45, r - 9.0),
        Vec3::new(3.2, 0.45, 18.2),        Vec3::new(-3.2, 0.45, 18.2),
        Vec3::new(6.0, 0.45, 0.0),         Vec3::new(-6.0, 0.45, 0.0),
        Vec3::new(0.0, 0.45, 6.2),         Vec3::new(0.0, 0.45, -6.2),
        Vec3::new(21.5, 0.45, 14.0),       Vec3::new(-21.5, 0.45, -14.0),
        Vec3::new(21.5, 0.45, -14.0),      Vec3::new(-21.5, 0.45, 14.0),
        Vec3::new(28.5, 0.45, 4.0),        Vec3::new(-28.5, 0.45, -4.0),
        Vec3::new(4.5, 0.45, -24.5),       Vec3::new(-4.5, 0.45, 24.5),
    ];

    let skylight_dir = Vec3::new(0.36, 0.68, 0.62).normalized();
    (b, relays, player_spawns, barrels, rubble, skylight_dir)
}

// =========================================================================
// SECTOR 06 // REACTOR ZIGGURAT (r = 40.0, wall_h = 24.0, 4-tier stepped pyramid)
// =========================================================================
fn build_sector_06_reactor_ziggurat(
    r: f32,
    rng: &mut Rng,
) -> (FloorBuilder, [Vec3; 3], [Vec3; 2], Vec<Vec3>, Vec<Vec3>, Vec3) {
    let wall_h = 24.0;
    let mut b = FloorBuilder::new(r, wall_h);

    let zig_light = palette::ALABASTER.lerp(palette::CONCRETE_OCHRE, 0.22).to_array();
    let zig_mid = palette::CONCRETE_MID.lerp(palette::STEEL, 0.24).to_array();
    let zig_dark = palette::CONCRETE_DARK.to_array();
    let zig_ochre = palette::CONCRETE_OCHRE.to_array();

    b.build_shell(zig_mid, zig_light, zig_dark, zig_ochre, 3, 15.0);
    let floor_id = b.floor_id;

    // Dramatic stepped brutalist roof skylight ribs casting geometric ziggurat shadows
    for &off in &[-24.0f32, -12.0, 12.0, 24.0] {
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, wall_h - 0.9, off), Vec3::new(r, 0.9, 1.1)),
            ROLE_OUTER_WALL,
            zig_dark,
            false,
            9999.0,
        );
    }

    // Tier 2: Inner Stepped Ziggurat Ring (y = 4.6m, [11.5..17.5]) with 4 wide cardinal stairs!
    let t2_y = 4.6;
    let t2_t = 0.65;
    let t2_in = 11.5f32;
    let t2_out = 17.5f32;
    for &sz in &[-1.0f32, 1.0f32] {
        let z0 = if sz > 0.0 { t2_in } else { -t2_out };
        let z1 = if sz > 0.0 { t2_out } else { -t2_in };
        b.push(
            Aabb::new(Vec3::new(-t2_out, t2_y - t2_t, z0), Vec3::new(t2_out, t2_y, z1)),
            ROLE_FOUNDATION,
            zig_light,
            false,
            9999.0,
        );
        b.elevated_deck_spots.push(Vec3::new(0.0, t2_y + 0.05, sz * 14.5));
    }
    for &sx in &[-1.0f32, 1.0f32] {
        let x0 = if sx > 0.0 { t2_in } else { -t2_out };
        let x1 = if sx > 0.0 { t2_out } else { -t2_in };
        b.push(
            Aabb::new(Vec3::new(x0, t2_y - t2_t, -t2_in), Vec3::new(x1, t2_y, t2_in)),
            ROLE_FOUNDATION,
            zig_light,
            false,
            9999.0,
        );
        b.elevated_deck_spots.push(Vec3::new(sx * 14.5, t2_y + 0.05, 0.0));
    }
    for &(px, pz) in &[
        (14.5f32, 14.5f32), (-14.5, 14.5), (14.5, -14.5), (-14.5, -14.5),
        (14.5, 5.8), (-14.5, 5.8), (14.5, -5.8), (-14.5, -5.8),
    ] {
        b.push(
            Aabb::from_center_half(Vec3::new(px, (t2_y - t2_t) * 0.5, pz), Vec3::new(0.8, (t2_y - t2_t) * 0.5, 0.8)),
            ROLE_LOAD_PILLAR,
            zig_dark,
            false,
            9999.0,
        );
    }
    // 4 Cardinal Ground Stairs climbing onto Tier 2 (9 steps, rise = 0.511m, tread = 0.85m, run = 7.65m)
    let run2 = 9.0 * 0.85;
    b.add_staircase(t2_out + run2, 0.0, -1.0, 0.0, 0.0, t2_y, 3.2, 9, 0.85, true, zig_mid);
    b.add_staircase(-(t2_out + run2), 0.0, 1.0, 0.0, 0.0, t2_y, 3.2, 9, 0.85, true, zig_mid);
    b.add_staircase(6.0, t2_out + run2, 0.0, -1.0, 0.0, t2_y, 3.2, 9, 0.85, true, zig_mid);
    b.add_staircase(-6.0, -(t2_out + run2), 0.0, 1.0, 0.0, t2_y, 3.2, 9, 0.85, true, zig_mid);

    // Tier 3: Mid Ziggurat Terrace Bastions (y = 9.0m, 4 monumental corner Ziggurat decks [23.0..33.0])
    let t3_y = 9.0;
    let t3_t = 0.75;
    let t3_in = 23.0f32;
    let t3_out = 33.5f32;
    let t3_c = (t3_in + t3_out) * 0.5;
    let t3_h = (t3_out - t3_in) * 0.5;
    let t4_y = 13.4;
    let t4_t = 0.75;

    for &(sx, sz) in &[(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let cx = sx * t3_c;
        let cz = sz * t3_c;
        b.push(
            Aabb::from_center_half(Vec3::new(cx, t3_y - t3_t * 0.5, cz), Vec3::new(t3_h, t3_t * 0.5, t3_h)),
            ROLE_FOUNDATION,
            zig_ochre,
            true,
            9999.0,
        );
        for &(lx, lz) in &[(-4.0f32, -4.0f32), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)] {
            b.push(
                Aabb::from_center_half(Vec3::new(cx + lx, (t3_y - t3_t) * 0.5, cz + lz), Vec3::new(0.85, (t3_y - t3_t) * 0.5, 0.85)),
                ROLE_LOAD_PILLAR,
                zig_dark,
                false,
                9999.0,
            );
        }
        // Bridge spur from Tier 2 corner (17.5) out to z = ±26.5 to launch Flight 2 up to Tier 3!
        let sp_z0 = if sz > 0.0 { t2_out } else { -27.5 };
        let sp_z1 = if sz > 0.0 { 27.5 } else { -t2_out };
        let sp_x0 = if sx > 0.0 { 12.2 } else { -16.8 };
        let sp_x1 = if sx > 0.0 { 16.8 } else { -12.2 };
        b.push(
            Aabb::new(Vec3::new(sp_x0, t2_y - t2_t, sp_z0), Vec3::new(sp_x1, t2_y, sp_z1)),
            ROLE_FOUNDATION,
            zig_mid,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(sx * 14.5, (t2_y - t2_t) * 0.5, sz * 25.5), Vec3::new(0.75, (t2_y - t2_t) * 0.5, 0.75)),
            ROLE_LOAD_PILLAR,
            zig_dark,
            false,
            9999.0,
        );
        // Flight 2: Tier 2 Spur (4.6m) -> Tier 3 Ziggurat (9.0m), 9 steps, rise = 0.489m, tread = 0.82m
        let run_f2 = 9.0 * 0.82;
        b.add_staircase(sx * (t3_in - run_f2), sz * 25.5, sx, 0.0, t2_y, t3_y, 2.8, 9, 0.82, false, zig_light);
        // Flight 3: Tier 3 Ziggurat (9.0m) -> Tier 4 Perimeter Parapet (13.4m), 9 steps, rise = 0.489m, tread = 0.82m
        let t4_in = 32.5f32;
        b.add_staircase(sx * (t4_in - run_f2), sz * 29.8, sx, 0.0, t3_y, t4_y, 2.5, 9, 0.82, false, zig_light);
        b.elevated_deck_spots.push(Vec3::new(cx, t3_y + 0.05, sz * 25.5));
    }

    // Tier 4: Soaring Outer Reactor Parapet Ring (y = 13.4m, [32.5..36.5]) + 4 Diagonal Sky-Walk Bridges!
    for &s in &[-1.0f32, 1.0f32] {
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, t4_y - t4_t * 0.5, s * 34.5), Vec3::new(36.5, t4_t * 0.5, 2.0)),
            ROLE_FOUNDATION,
            zig_light,
            true,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(s * 34.5, t4_y - t4_t * 0.5, 0.0), Vec3::new(2.0, t4_t * 0.5, 32.5)),
            ROLE_FOUNDATION,
            zig_light,
            true,
            9999.0,
        );
        // Cantilevered Reactor Drop-Walks overlooking the central shaft
        b.push(
            Aabb::from_center_half(Vec3::new(s * 24.5, t4_y - t4_t * 0.5, 0.0), Vec3::new(8.0, t4_t * 0.5, 1.85)),
            ROLE_FOUNDATION,
            zig_ochre,
            true,
            9999.0,
        );
        for &off in &[-14.0f32, 14.0f32] {
            b.push(
                Aabb::from_center_half(Vec3::new(off, (t4_y - t4_t) * 0.5, s * 35.5), Vec3::new(0.8, (t4_y - t4_t) * 0.5, 0.8)),
                ROLE_LOAD_PILLAR,
                zig_dark,
                false,
                9999.0,
            );
            b.push(
                Aabb::from_center_half(Vec3::new(s * 35.5, (t4_y - t4_t) * 0.5, off), Vec3::new(0.8, (t4_y - t4_t) * 0.5, 0.8)),
                ROLE_LOAD_PILLAR,
                zig_dark,
                false,
                9999.0,
            );
        }
    }

    // 14 Destructible Weak Reactor Pillars with Cascading Overhang Vaults!
    let traps = [
        (7.8f32, 7.8f32), (-7.8, 7.8), (7.8, -7.8), (-7.8, -7.8),
        (24.0, 9.5), (-24.0, 9.5), (24.0, -9.5), (-24.0, -9.5),
        (9.5, 25.5), (-9.5, 25.5), (9.5, -25.5), (-9.5, -25.5),
        (29.0, 0.0), (-29.0, 0.0),
    ];
    for (idx, &(bx, bz)) in traps.iter().enumerate() {
        let px = bx + rng.range_f32(-0.4, 0.4);
        let pz = bz + rng.range_f32(-0.4, 0.4);
        let upper = if idx % 2 == 0 {
            Some((Vec3::new(0.8, 0.0, -0.8), Vec3::new(1.5, 0.45, 1.5)))
        } else {
            None
        };
        b.add_weak_pillar_trap(px, pz, 0.0, 6.8, floor_id, Vec3::new(2.3, 0.55, 2.1), zig_ochre, zig_light, zig_mid, upper, 84.0);
    }

    // 8 Destructible Blast-Cover Walls in mid aisles
    for &(cx, cz, along_z) in &[
        (20.5f32, 5.4f32, true), (20.5, -5.4, true), (-20.5, 5.4, true), (-20.5, -5.4, true),
        (5.4, 21.5, false), (-5.4, 21.5, false), (5.4, -21.5, false), (-5.4, -21.5, false),
    ] {
        let h = if along_z { Vec3::new(0.55, 1.25, 2.1) } else { Vec3::new(2.1, 1.25, 0.55) };
        b.add_weak_wall(Vec3::new(cx, 1.25, cz), h, floor_id, zig_mid, true, 68.0);
    }

    let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let relays = [
        Vec3::new(0.0, 1.65, -28.0),
        Vec3::new(side * t3_c, t3_y + 1.45, side * 25.5),
        Vec3::new(-side * 22.0, t4_y + 1.45, 0.0),
    ];
    let player_spawns = [Vec3::new(0.0, 0.05, r - 5.5), Vec3::new(0.0, 0.05, -(r - 6.5))];
    let barrels = vec![
        Vec3::new(19.0, 0.75, 10.0), Vec3::new(-19.0, 0.75, -10.0),
        Vec3::new(19.0, 0.75, -10.0), Vec3::new(-19.0, 0.75, 10.0),
        Vec3::new(10.0, 0.75, -21.0), Vec3::new(-10.0, 0.75, 21.0),
        Vec3::new(28.0, 0.75, 4.5), Vec3::new(-28.0, 0.75, -4.5),
    ];
    let rubble = vec![
        Vec3::new(3.0, 0.45, r - 9.0), Vec3::new(-3.0, 0.45, r - 9.0),
        Vec3::new(6.2, 0.45, 0.0), Vec3::new(-6.2, 0.45, 0.0),
        Vec3::new(0.0, 0.45, 6.2), Vec3::new(0.0, 0.45, -6.2),
        Vec3::new(22.0, 0.45, 14.0), Vec3::new(-22.0, 0.45, -14.0),
        Vec3::new(22.0, 0.45, -14.0), Vec3::new(-22.0, 0.45, 14.0),
        Vec3::new(30.0, 0.45, -4.0), Vec3::new(-30.0, 0.45, 4.0),
    ];
    let skylight_dir = Vec3::new(0.46, 0.72, 0.52).normalized();
    (b, relays, player_spawns, barrels, rubble, skylight_dir)
}

// =========================================================================
// SECTOR 07 // HANGING AQUEDUCT (r = 42.0, wall_h = 25.0, criss-cross viaducts)
// =========================================================================
fn build_sector_07_hanging_aqueduct(
    r: f32,
    rng: &mut Rng,
) -> (FloorBuilder, [Vec3; 3], [Vec3; 2], Vec<Vec3>, Vec<Vec3>, Vec3) {
    let wall_h = 25.0;
    let mut b = FloorBuilder::new(r, wall_h);

    let aq_light = palette::ALABASTER.lerp(palette::SLATE_HAZE, 0.28).to_array();
    let aq_mid = palette::CONCRETE_MID.lerp(palette::SLATE_HAZE, 0.22).to_array();
    let aq_dark = palette::STEEL.to_array();
    let aq_ochre = palette::CONCRETE_OCHRE.to_array();

    b.build_shell(aq_mid, aq_light, aq_dark, aq_ochre, 3, 15.5);
    let floor_id = b.floor_id;

    // Soaring concrete aqueduct overhead skylight trusses
    for &off in &[-26.0f32, 0.0, 26.0] {
        if off.abs() > 4.0 {
            b.push(
                Aabb::from_center_half(Vec3::new(off, wall_h - 1.0, 0.0), Vec3::new(1.2, 1.0, r)),
                ROLE_OUTER_WALL,
                aq_dark,
                false,
                9999.0,
            );
        }
    }

    // Twin Monumental East-West Lower Aqueduct Causeways (y = 4.8m, z = ±15.0, spanning x = -36..36)
    let low_y = 4.8;
    let low_t = 0.70;
    let high_y = 9.2;
    let high_t = 0.75;
    let sky_y = 13.4;
    let sky_t = 0.75;

    for &sz in &[-1.0f32, 1.0f32] {
        let zc = sz * 15.0;
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, low_y - low_t * 0.5, zc), Vec3::new(36.5, low_t * 0.5, 2.8)),
            ROLE_FOUNDATION,
            aq_light,
            false,
            9999.0,
        );
        // Aqueduct arch piers spaced generously across the span (leaving central x in [-6, 6] open!)
        for &px in &[-32.0f32, -22.0, -10.5, 10.5, 22.0, 32.0] {
            b.push(
                Aabb::from_center_half(Vec3::new(px, (low_y - low_t) * 0.5, zc), Vec3::new(0.85, (low_y - low_t) * 0.5, 0.95)),
                ROLE_LOAD_PILLAR,
                aq_dark,
                false,
                9999.0,
            );
        }
        // Twin Ground Stairs ascending onto each East-West Lower Aqueduct (9 steps, rise = 0.533m, tread = 0.86m)
        let run_low = 9.0 * 0.86;
        b.add_staircase(7.0, zc + sz * (2.8 + run_low), 0.0, -sz, 0.0, low_y, 3.0, 9, 0.86, true, aq_mid);
        b.add_staircase(-7.0, zc + sz * (2.8 + run_low), 0.0, -sz, 0.0, low_y, 3.0, 9, 0.86, true, aq_mid);
        b.elevated_deck_spots.push(Vec3::new(0.0, low_y + 0.05, zc));
        b.elevated_deck_spots.push(Vec3::new(sz * 25.0, low_y + 0.05, zc));
    }

    // Twin Monumental North-South Upper Aqueduct Viaducts (y = 9.2m, x = ±16.0, spanning z = -36..36)
    for &sx in &[-1.0f32, 1.0f32] {
        let xc = sx * 16.0;
        b.push(
            Aabb::from_center_half(Vec3::new(xc, high_y - high_t * 0.5, 0.0), Vec3::new(2.8, high_t * 0.5, 36.5)),
            ROLE_FOUNDATION,
            aq_ochre,
            true,
            9999.0,
        );
        for &pz in &[-32.0f32, -22.0, -8.5, 8.5, 22.0, 32.0] {
            b.push(
                Aabb::from_center_half(Vec3::new(xc, (high_y - high_t) * 0.5, pz), Vec3::new(0.90, (high_y - high_t) * 0.5, 0.90)),
                ROLE_LOAD_PILLAR,
                aq_dark,
                false,
                9999.0,
            );
        }
        // 2 Intersecting Stairs climbing from Lower Aqueduct (4.8m, z=±15) up to Upper Viaduct (9.2m, x=±16)!
        // 9 steps, rise = 0.489m, tread = 0.84m, run = 7.56m
        let run_hi = 9.0 * 0.84;
        for &sz in &[-1.0f32, 1.0f32] {
            b.add_staircase(
                sx * (18.8 + run_hi),
                sz * 15.0,
                -sx,
                0.0,
                low_y,
                high_y,
                2.6,
                9,
                0.84,
                false,
                aq_light,
            );
        }
        b.elevated_deck_spots.push(Vec3::new(xc, high_y + 0.05, 0.0));
        b.elevated_deck_spots.push(Vec3::new(xc, high_y + 0.05, sx * 26.0));
    }

    // High Perimeter Sky-Sluice Walkways (y = 13.4m) at North & South Ends (z = ±33.5) with Stairs from Upper Viaducts!
    for &sz in &[-1.0f32, 1.0f32] {
        let zc = sz * 34.0;
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, sky_y - sky_t * 0.5, zc), Vec3::new(34.0, sky_t * 0.5, 2.4)),
            ROLE_FOUNDATION,
            aq_light,
            true,
            9999.0,
        );
        for &px in &[-28.0f32, 0.0, 28.0] {
            b.push(
                Aabb::from_center_half(Vec3::new(px, (sky_y - sky_t) * 0.5, sz * 35.4), Vec3::new(0.85, (sky_y - sky_t) * 0.5, 0.85)),
                ROLE_LOAD_PILLAR,
                aq_dark,
                false,
                9999.0,
            );
        }
        // Staircase climbing along Upper Viaduct x = ±16 from y = 9.2m -> 13.4m (8 steps, rise = 0.525m, tread = 0.85m)
        let run_sky = 8.0 * 0.85;
        b.add_staircase(sz * 16.0, sz * (31.6 - run_sky), 0.0, sz, high_y, sky_y, 2.5, 8, 0.85, false, aq_light);
    }

    // 4 Corner Cistern Bastions (y = 4.8m) connected cleanly to the Lower Aqueducts
    for &(sx, sz) in &[(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        b.push(
            Aabb::from_center_half(Vec3::new(sx * 31.0, low_y - low_t * 0.5, sz * 25.0), Vec3::new(5.5, low_t * 0.5, 5.5)),
            ROLE_FOUNDATION,
            aq_mid,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(sx * 34.5, (low_y - low_t) * 0.5, sz * 28.5), Vec3::new(0.9, (low_y - low_t) * 0.5, 0.9)),
            ROLE_LOAD_PILLAR,
            aq_dark,
            false,
            9999.0,
        );
    }

    // 16 Destructible Weak Aqueduct Traps (cascading concrete arches & canyon ceiling blocks!)
    let traps = [
        (8.0f32, 7.6f32), (-8.0, 7.6), (8.0, -7.6), (-8.0, -7.6),
        (25.5, 6.2), (-25.5, 6.2), (25.5, -6.2), (-25.5, -6.2),
        (7.5, 27.0), (-7.5, 27.0), (7.5, -27.0), (-7.5, -27.0),
        (33.5, 0.0), (-33.5, 0.0), (24.5, 23.5), (-24.5, -23.5),
    ];
    for (idx, &(bx, bz)) in traps.iter().enumerate() {
        let px = bx + rng.range_f32(-0.4, 0.4);
        let pz = bz + rng.range_f32(-0.4, 0.4);
        let upper = if idx < 8 {
            Some((Vec3::new(0.85, 0.0, 0.65), Vec3::new(1.5, 0.45, 1.4)))
        } else {
            None
        };
        b.add_weak_pillar_trap(px, pz, 0.0, 6.6, floor_id, Vec3::new(2.2, 0.55, 2.2), aq_ochre, aq_light, aq_mid, upper, 84.0);
    }

    // Destructible Canyon Sluice Barriers
    for &(cx, cz, along_z) in &[
        (0.0f32, 22.0f32, false), (0.0, -22.0, false),
        (23.0, 0.0, true), (-23.0, 0.0, true),
        (11.5, 0.0, true), (-11.5, 0.0, true),
    ] {
        let h = if along_z { Vec3::new(0.55, 1.35, 2.2) } else { Vec3::new(2.2, 1.35, 0.55) };
        b.add_weak_wall(Vec3::new(cx, 1.35, cz), h, floor_id, aq_ochre, true, 70.0);
    }

    let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let relays = [
        Vec3::new(0.0, low_y + 1.45, -15.0),
        Vec3::new(side * 16.0, high_y + 1.45, 0.0),
        Vec3::new(-side * 18.0, sky_y + 1.45, side * 34.0),
    ];
    let player_spawns = [Vec3::new(0.0, 0.05, r - 5.2), Vec3::new(0.0, 0.05, -(r - 5.2))];
    let barrels = vec![
        Vec3::new(20.0, 0.75, 9.0), Vec3::new(-20.0, 0.75, -9.0),
        Vec3::new(20.0, 0.75, -9.0), Vec3::new(-20.0, 0.75, 9.0),
        Vec3::new(9.5, 0.75, 20.5), Vec3::new(-9.5, 0.75, -20.5),
        Vec3::new(30.0, 0.75, 0.0), Vec3::new(-30.0, 0.75, 0.0),
    ];
    let rubble = vec![
        Vec3::new(2.8, 0.45, r - 9.0), Vec3::new(-2.8, 0.45, r - 9.0),
        Vec3::new(6.0, 0.45, 0.0), Vec3::new(-6.0, 0.45, 0.0),
        Vec3::new(0.0, 0.45, 6.4), Vec3::new(0.0, 0.45, -6.4),
        Vec3::new(19.0, 0.45, 22.0), Vec3::new(-19.0, 0.45, -22.0),
        Vec3::new(29.0, 0.45, 9.0), Vec3::new(-29.0, 0.45, -9.0),
    ];
    let skylight_dir = Vec3::new(0.32, 0.78, 0.54).normalized();
    (b, relays, player_spawns, barrels, rubble, skylight_dir)
}

// =========================================================================
// SECTOR 08 // BRUTALIST PANOPTICON (r = 44.0, wall_h = 26.0, 4-story mega fortress)
// =========================================================================
fn build_sector_08_brutalist_panopticon(
    r: f32,
    rng: &mut Rng,
) -> (FloorBuilder, [Vec3; 3], [Vec3; 2], Vec<Vec3>, Vec<Vec3>, Vec3) {
    let wall_h = 26.0;
    let mut b = FloorBuilder::new(r, wall_h);

    let pan_light = palette::ALABASTER.lerp(palette::CONCRETE_OCHRE, 0.14).to_array();
    let pan_mid = palette::CONCRETE_MID.lerp(palette::CONCRETE_DARK, 0.20).to_array();
    let pan_dark = palette::CONCRETE_DARK.to_array();
    let pan_ochre = palette::CONCRETE_OCHRE.to_array();

    b.build_shell(pan_mid, pan_light, pan_dark, pan_ochre, 3, 16.0);
    let floor_id = b.floor_id;

    // Monumental Panopticon Ring Roof Beams framing the abyssal skylight
    for &s in &[-1.0f32, 1.0f32] {
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, wall_h - 1.1, s * 18.0), Vec3::new(r, 1.1, 1.4)),
            ROLE_OUTER_WALL,
            pan_dark,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(s * 18.0, wall_h - 1.1, 0.0), Vec3::new(1.4, 1.1, r)),
            ROLE_OUTER_WALL,
            pan_dark,
            false,
            9999.0,
        );
    }

    // 1. Concentric Inner Panopticon Bunker Ring (radius ~14m) with 4 open cardinal gates + 4 weak breach gates!
    let ring_y = 4.6;
    let ring_t = 0.65;
    for &(sx, sz) in &[(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        // Quadrant armored bastion block around inner ring [10.8..16.8]
        b.push(
            Aabb::from_center_half(Vec3::new(sx * 13.8, ring_y - ring_t * 0.5, sz * 13.8), Vec3::new(3.2, ring_t * 0.5, 3.2)),
            ROLE_FOUNDATION,
            pan_light,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(sx * 15.6, (ring_y - ring_t) * 0.5, sz * 15.6), Vec3::new(0.85, (ring_y - ring_t) * 0.5, 0.85)),
            ROLE_LOAD_PILLAR,
            pan_dark,
            false,
            9999.0,
        );
        // Destructible diagonal breach wall guarding inner bunker quadrant
        b.add_weak_wall(
            Vec3::new(sx * 11.4, 1.85, sz * 13.8),
            Vec3::new(0.50, 1.85, 2.25),
            floor_id,
            pan_ochre,
            true,
            76.0,
        );
        b.elevated_deck_spots.push(Vec3::new(sx * 13.8, ring_y + 0.05, sz * 13.8));
    }
    // Connecting bridges between the 4 inner quadrant decks forming a full elevated inner Panopticon ring!
    for &s in &[-1.0f32, 1.0f32] {
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, ring_y - ring_t * 0.5, s * 13.8), Vec3::new(10.6, ring_t * 0.5, 2.1)),
            ROLE_FOUNDATION,
            pan_mid,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(s * 13.8, ring_y - ring_t * 0.5, 0.0), Vec3::new(2.1, ring_t * 0.5, 10.6)),
            ROLE_FOUNDATION,
            pan_mid,
            false,
            9999.0,
        );
    }
    // 4 Ground Stairs climbing onto Inner Panopticon Ring (9 steps, rise = 0.511m, tread = 0.85m, run = 7.65m)
    let run_in = 9.0 * 0.85;
    b.add_staircase(15.9 + run_in, 0.0, -1.0, 0.0, 0.0, ring_y, 3.2, 9, 0.85, true, pan_mid);
    b.add_staircase(-(15.9 + run_in), 0.0, 1.0, 0.0, 0.0, ring_y, 3.2, 9, 0.85, true, pan_mid);
    b.add_staircase(6.2, 15.9 + run_in, 0.0, -1.0, 0.0, ring_y, 3.2, 9, 0.85, true, pan_mid);
    b.add_staircase(-6.2, -(15.9 + run_in), 0.0, 1.0, 0.0, ring_y, 3.2, 9, 0.85, true, pan_mid);

    // 2. 4 Colossal 3-Story Corner Watchtowers (y = 4.6m -> 9.2m -> 13.6m) connected by Soaring Ramparts!
    let t2_y = 9.2;
    let t2_t = 0.75;
    let t3_y = 13.6;
    let t3_t = 0.75;
    for &(sx, sz) in &[(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let tx = sx * 31.5;
        let tz = sz * 31.5;
        // Watchtower Tier 2 Deck (y = 9.2m, 14x14m)
        b.push(
            Aabb::from_center_half(Vec3::new(tx, t2_y - t2_t * 0.5, tz), Vec3::new(7.0, t2_t * 0.5, 7.0)),
            ROLE_FOUNDATION,
            pan_ochre,
            true,
            9999.0,
        );
        // Watchtower Tier 3 Crown Deck (y = 13.6m, 10x10m outer corner)
        b.push(
            Aabb::from_center_half(Vec3::new(sx * 34.5, t3_y - t3_t * 0.5, sz * 34.5), Vec3::new(4.8, t3_t * 0.5, 4.8)),
            ROLE_FOUNDATION,
            pan_light,
            true,
            9999.0,
        );
        for &(lx, lz) in &[(-5.6f32, -5.6f32), (5.6, -5.6), (-5.6, 5.6), (5.6, 5.6)] {
            b.push(
                Aabb::from_center_half(Vec3::new(tx + lx, (t2_y - t2_t) * 0.5, tz + lz), Vec3::new(0.95, (t2_y - t2_t) * 0.5, 0.95)),
                ROLE_LOAD_PILLAR,
                pan_dark,
                false,
                9999.0,
            );
        }
        b.push(
            Aabb::from_center_half(Vec3::new(sx * 38.2, (t3_y - t3_t) * 0.5, sz * 38.2), Vec3::new(0.95, (t3_y - t3_t) * 0.5, 0.95)),
            ROLE_LOAD_PILLAR,
            pan_dark,
            false,
            9999.0,
        );
        // Feeder spur from Inner Ring (16.8) -> Watchtower Stair Launch (z = ±27.5)
        let sp_z0 = if sz > 0.0 { 16.8 } else { -29.2 };
        let sp_z1 = if sz > 0.0 { 29.2 } else { -16.8 };
        let sp_x0 = if sx > 0.0 { 12.2 } else { -16.8 };
        let sp_x1 = if sx > 0.0 { 16.8 } else { -12.2 };
        b.push(
            Aabb::new(Vec3::new(sp_x0, ring_y - ring_t, sp_z0), Vec3::new(sp_x1, ring_y, sp_z1)),
            ROLE_FOUNDATION,
            pan_mid,
            false,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(sx * 14.5, (ring_y - ring_t) * 0.5, sz * 27.5), Vec3::new(0.75, (ring_y - ring_t) * 0.5, 0.75)),
            ROLE_LOAD_PILLAR,
            pan_dark,
            false,
            9999.0,
        );
        // Flight A: Feeder Spur (4.6m) -> Watchtower Tier 2 (9.2m), 9 steps, rise = 0.511m, tread = 0.85m
        let run_a = 9.0 * 0.85;
        b.add_staircase(sx * (24.5 - run_a), sz * 27.5, sx, 0.0, ring_y, t2_y, 2.8, 9, 0.85, false, pan_light);
        // Flight B: Watchtower Tier 2 (9.2m) -> Crown Tier 3 (13.6m), 9 steps, rise = 0.489m, tread = 0.82m
        let run_b = 9.0 * 0.82;
        b.add_staircase(sx * (29.7 - run_b), sz * 32.5, sx, 0.0, t2_y, t3_y, 2.4, 9, 0.82, false, pan_light);
        b.elevated_deck_spots.push(Vec3::new(sx * 29.0, t2_y + 0.05, sz * 27.5));
    }

    // 3. Soaring Perimeter Rampart Bridges (y = 13.6m) linking all 4 Watchtower Crowns + Cardinal Overlooks!
    for &s in &[-1.0f32, 1.0f32] {
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, t3_y - t3_t * 0.5, s * 36.2), Vec3::new(29.8, t3_t * 0.5, 2.1)),
            ROLE_FOUNDATION,
            pan_light,
            true,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(s * 36.2, t3_y - t3_t * 0.5, 0.0), Vec3::new(2.1, t3_t * 0.5, 29.8)),
            ROLE_FOUNDATION,
            pan_light,
            true,
            9999.0,
        );
        // Dramatic inner Panopticon Sky-Spurs jutting toward the central abyssal shaft!
        b.push(
            Aabb::from_center_half(Vec3::new(s * 24.5, t3_y - t3_t * 0.5, 0.0), Vec3::new(9.6, t3_t * 0.5, 1.9)),
            ROLE_FOUNDATION,
            pan_ochre,
            true,
            9999.0,
        );
        b.push(
            Aabb::from_center_half(Vec3::new(0.0, t3_y - t3_t * 0.5, s * 24.5), Vec3::new(1.9, t3_t * 0.5, 9.6)),
            ROLE_FOUNDATION,
            pan_ochre,
            true,
            9999.0,
        );
        for &off in &[-15.0f32, 15.0f32] {
            b.push(
                Aabb::from_center_half(Vec3::new(off, (t3_y - t3_t) * 0.5, s * 37.5), Vec3::new(0.85, (t3_y - t3_t) * 0.5, 0.85)),
                ROLE_LOAD_PILLAR,
                pan_dark,
                false,
                9999.0,
            );
            b.push(
                Aabb::from_center_half(Vec3::new(s * 37.5, (t3_y - t3_t) * 0.5, off), Vec3::new(0.85, (t3_y - t3_t) * 0.5, 0.85)),
                ROLE_LOAD_PILLAR,
                pan_dark,
                false,
                9999.0,
            );
        }
    }

    // 4. 18 Destructible Weak Panopticon Vault Pillars!
    let traps = [
        (7.8f32, 7.8f32), (-7.8, 7.8), (7.8, -7.8), (-7.8, -7.8),
        (25.5, 9.5), (-25.5, 9.5), (25.5, -9.5), (-25.5, -9.5),
        (9.5, 29.0), (-9.5, 29.0), (9.5, -29.0), (-9.5, -29.0),
        (33.0, 14.0), (-33.0, 14.0), (33.0, -14.0), (-33.0, -14.0),
        (31.0, 0.0), (-31.0, 0.0),
    ];
    for (idx, &(bx, bz)) in traps.iter().enumerate() {
        let px = bx + rng.range_f32(-0.4, 0.4);
        let pz = bz + rng.range_f32(-0.4, 0.4);
        let upper = if idx % 2 == 0 {
            Some((Vec3::new(0.9, 0.0, -0.7), Vec3::new(1.5, 0.45, 1.45)))
        } else {
            None
        };
        b.add_weak_pillar_trap(px, pz, 0.0, 6.8, floor_id, Vec3::new(2.35, 0.55, 2.15), pan_ochre, pan_light, pan_mid, upper, 88.0);
    }

    // Tactical low cover walls across outer kill-zones
    for &(cx, cz, along_z) in &[
        (21.0f32, 5.5f32, true), (21.0, -5.5, true), (-21.0, 5.5, true), (-21.0, -5.5, true),
        (5.5, 23.0, false), (-5.5, 23.0, false), (5.5, -23.0, false), (-5.5, -23.0, false),
    ] {
        let h = if along_z { Vec3::new(0.55, 1.15, 2.1) } else { Vec3::new(2.1, 1.15, 0.55) };
        b.add_weak_wall(Vec3::new(cx, 1.15, cz), h, floor_id, pan_mid, false, 72.0);
    }

    let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let relays = [
        Vec3::new(0.0, 1.65, -31.5),
        Vec3::new(side * 29.0, t2_y + 1.45, side * 27.5),
        Vec3::new(-side * 20.0, t3_y + 1.45, 0.0),
    ];
    let player_spawns = [Vec3::new(0.0, 0.05, r - 5.5), Vec3::new(0.0, 0.05, -(r - 6.5))];
    let barrels = vec![
        Vec3::new(20.0, 0.75, 11.0), Vec3::new(-20.0, 0.75, -11.0),
        Vec3::new(20.0, 0.75, -11.0), Vec3::new(-20.0, 0.75, 11.0),
        Vec3::new(11.0, 0.75, 22.0), Vec3::new(-11.0, 0.75, -22.0),
        Vec3::new(34.0, 0.75, 5.0), Vec3::new(-34.0, 0.75, -5.0),
        Vec3::new(5.0, 0.75, -34.0), Vec3::new(-5.0, 0.75, 34.0),
    ];
    let rubble = vec![
        Vec3::new(3.0, 0.45, r - 9.5), Vec3::new(-3.0, 0.45, r - 9.5),
        Vec3::new(6.2, 0.45, 0.0), Vec3::new(-6.2, 0.45, 0.0),
        Vec3::new(0.0, 0.45, 6.4), Vec3::new(0.0, 0.45, -6.4),
        Vec3::new(23.0, 0.45, 16.0), Vec3::new(-23.0, 0.45, -16.0),
        Vec3::new(23.0, 0.45, -16.0), Vec3::new(-23.0, 0.45, 16.0),
        Vec3::new(32.0, 0.45, -5.0), Vec3::new(-32.0, 0.45, 5.0),
        Vec3::new(5.0, 0.45, -26.0), Vec3::new(-5.0, 0.45, 26.0),
    ];
    let skylight_dir = Vec3::new(0.42, 0.64, 0.64).normalized();
    (b, relays, player_spawns, barrels, rubble, skylight_dir)
}

// =========================================================================
// SECTOR DUEL // MIRROR VAULT (r = 22.0, wall_h = 18.0, strict Rotational180)
// =========================================================================
fn build_sector_duel_mirror_vault(
    r: f32,
    seed: u64,
) -> (FloorBuilder, [Vec3; 3], [Vec3; 2], Vec<Vec3>, Vec<Vec3>, Vec3) {
    let wall_h = 18.0;
    let mut b = FloorBuilder::new(r, wall_h);

    let alabaster = palette::ALABASTER.to_array();
    let mid = palette::CONCRETE_MID.to_array();
    let steel = palette::STEEL.to_array();
    let ochre = palette::CONCRETE_OCHRE.to_array();

    b.build_shell(mid, alabaster, steel, ochre, 1, 13.0);
    let floor_id = b.floor_id;

    // 180-degree symmetric overhead skylight truss beams.
    b.push(Aabb::new(Vec3::new(-r, wall_h - 1.2, -r * 0.50), Vec3::new(r, wall_h, -r * 0.50 + 1.8)), ROLE_OUTER_WALL, steel, false, 9999.0);
    b.push(Aabb::new(Vec3::new(-r, wall_h - 1.2, r * 0.50 - 1.8), Vec3::new(r, wall_h, r * 0.50)), ROLE_OUTER_WALL, steel, false, 9999.0);
    b.push(Aabb::new(Vec3::new(-r * 0.50, wall_h - 1.0, -r), Vec3::new(-r * 0.50 + 1.8, wall_h + 0.3, r)), ROLE_OUTER_WALL, steel, false, 9999.0);
    b.push(Aabb::new(Vec3::new(r * 0.50 - 1.8, wall_h - 1.0, -r), Vec3::new(r * 0.50, wall_h + 0.3, r)), ROLE_OUTER_WALL, steel, false, 9999.0);

    // 2 Strictly 180-Symmetric Elevated Flank Catwalks (y = 4.4m) with 4 Symmetric 9-Step Stairs.
    let deck_y = 4.4;
    let deck_t = 0.65;
    let cat_in = r - 7.6;  // 14.4
    let cat_out = r - 2.2; // 19.8
    let cat_mid = (cat_in + cat_out) * 0.5; // 17.1
    let cat_half_z = 11.2;

    for &sx in &[-1.0f32, 1.0f32] {
        let xmin = if sx > 0.0 { cat_in } else { -cat_out };
        let xmax = if sx > 0.0 { cat_out } else { -cat_in };
        b.push(
            Aabb::new(Vec3::new(xmin, deck_y - deck_t, -cat_half_z), Vec3::new(xmax, deck_y, cat_half_z)),
            ROLE_FOUNDATION,
            alabaster,
            false,
            9999.0,
        );
        for &pz in &[-9.0f32, 0.0, 9.0] {
            b.push(
                Aabb::from_center_half(
                    Vec3::new(sx * (cat_out - 0.95), (deck_y - deck_t) * 0.5, pz),
                    Vec3::new(0.80, (deck_y - deck_t) * 0.5, 0.80),
                ),
                ROLE_LOAD_PILLAR,
                steel,
                false,
                9999.0,
            );
        }
        // Symmetric North & South stairs climbing onto each flank catwalk (9 steps, rise = 0.489m, tread = 0.82m)
        let run = 9.0 * 0.82; // 7.38 -> ends at ±18.58 (3.42m clear of outer wall!)
        for &sz in &[-1.0f32, 1.0f32] {
            b.add_staircase(
                sx * cat_mid,
                sz * (cat_half_z + run),
                0.0,
                -sz,
                0.0,
                deck_y,
                2.8,
                9,
                0.82,
                true,
                mid,
            );
        }
        b.elevated_deck_spots.push(Vec3::new(sx * cat_mid, deck_y + 0.05, 0.0));
        b.elevated_deck_spots.push(Vec3::new(sx * cat_mid, deck_y + 0.05, sx * 7.5));
        b.elevated_deck_spots.push(Vec3::new(sx * cat_mid, deck_y + 0.05, -sx * 7.5));
    }

    // 8 Strictly 180-Symmetric Weak Pillar Collapse Traps (4 rotational pairs).
    let duel_pairs = [
        (8.4f32, 4.2f32, 6.4f32),
        (4.8, -9.6, 7.2),
        (10.6, -5.8, 6.4),
        (7.4, 11.4, 7.2),
    ];
    for &(px, pz, ph) in &duel_pairs {
        for &rot in &[1.0f32, -1.0f32] {
            b.add_weak_pillar_trap(
                rot * px,
                rot * pz,
                0.0,
                ph,
                floor_id,
                Vec3::new(2.25, 0.55, 1.85),
                ochre,
                alabaster,
                mid,
                Some((Vec3::new(rot * 1.1, 0.0, -rot * 0.7), Vec3::new(1.35, 0.45, 1.25))),
                72.0,
            );
        }
    }

    // 6 Strictly 180-Symmetric Low Cover Barriers (clear center N-S sightline!).
    for &(cx, cz, along_z) in &[
        (4.6f32, 13.4f32, false),
        (-4.6, 13.4, false),
        (11.4, 0.0, true),
    ] {
        let half = if along_z { Vec3::new(0.55, 1.05, 2.3) } else { Vec3::new(1.85, 1.05, 0.55) };
        for &rot in &[1.0f32, -1.0f32] {
            b.add_weak_wall(
                Vec3::new(rot * cx, 1.05, rot * cz),
                half,
                floor_id,
                mid,
                false,
                60.0,
            );
        }
    }

    // Relays: 2 equidistant elevated catwalk relays + 1 off-sightline ground relay (>=13m from both).
    let parity = if seed % 2 == 0 { 1.0 } else { -1.0 };
    let relays = [
        Vec3::new(cat_mid, deck_y + 1.45, 0.0),
        Vec3::new(-cat_mid, deck_y + 1.45, 0.0),
        Vec3::new(parity * 2.4, 1.65, parity * 11.4),
    ];

    let player_spawns = [
        Vec3::new(0.0, 0.05, r - 4.8),
        Vec3::new(0.0, 0.05, -(r - 4.8)),
    ];

    // Strictly 180-symmetric explosive barrels.
    let barrels = vec![
        Vec3::new(7.2, 0.75, 1.2),  Vec3::new(-7.2, 0.75, -1.2),
        Vec3::new(3.0, 0.75, -7.8), Vec3::new(-3.0, 0.75, 7.8),
    ];

    // Strictly 180-symmetric kickable concrete rubble (all clear of cover walls & pillars).
    let rubble = vec![
        Vec3::new(1.8, 0.45, 14.2),  Vec3::new(-1.8, 0.45, -14.2),
        Vec3::new(-1.8, 0.45, 14.2), Vec3::new(1.8, 0.45, -14.2),
        Vec3::new(6.2, 0.45, 6.4),   Vec3::new(-6.2, 0.45, -6.4),
        Vec3::new(12.2, 0.45, 3.2),  Vec3::new(-12.2, 0.45, -3.2),
        Vec3::new(5.8, 0.45, -4.6),  Vec3::new(-5.8, 0.45, 4.6),
    ];

    let skylight_dir = Vec3::new(0.30, 0.88, 0.30).normalized();
    (b, relays, player_spawns, barrels, rubble, skylight_dir)
}

// =========================================================================
// VERIFIED ENTITY, RELAY, ANCHOR & ENEMY PLACEMENT PIPELINE
// =========================================================================

fn find_clear_ground_near(
    preferred: Vec3,
    radius: f32,
    height: f32,
    arena_r: f32,
    slabs: &[SlabSpec],
) -> Option<Vec3> {
    if is_walkable_ground_spot(preferred, radius, height, arena_r, slabs) {
        return Some(preferred);
    }
    for &ring in &[1.2f32, 2.2, 3.4, 4.8] {
        for k in 0..8 {
            let ang = (k as f32) * std::f32::consts::FRAC_PI_4;
            let cand = Vec3::new(
                preferred.x + ang.cos() * ring,
                preferred.y,
                preferred.z + ang.sin() * ring,
            );
            if is_walkable_ground_spot(cand, radius, height, arena_r, slabs) {
                return Some(cand);
            }
        }
    }
    None
}

fn find_clear_aerial_near(
    preferred: Vec3,
    radius: f32,
    arena_r: f32,
    slabs: &[SlabSpec],
) -> Option<Vec3> {
    if is_aerial_spot_clear(preferred, radius, arena_r, slabs) {
        return Some(preferred);
    }
    for &dy in &[0.0f32, 1.2, -1.0, 2.0] {
        for &ring in &[1.5f32, 3.0, 4.5] {
            for k in 0..8 {
                let ang = (k as f32) * std::f32::consts::FRAC_PI_4;
                let cand = Vec3::new(
                    preferred.x + ang.cos() * ring,
                    (preferred.y + dy).clamp(3.6, 9.5),
                    preferred.z + ang.sin() * ring,
                );
                if is_aerial_spot_clear(cand, radius, arena_r, slabs) {
                    return Some(cand);
                }
            }
        }
    }
    None
}

/// Validates and repairs the 3 Core Relay positions so every relay is:
/// - Clear of slabs (`is_point_clear_of_slabs`)
/// - At least `10.5m` horizontally from the central elevator shaft
/// - At least `13.0m` away from the other 2 relays
fn finalize_relays(
    raw: [Vec3; 3],
    arena_r: f32,
    slabs: &[SlabSpec],
    elevated_spots: &[Vec3],
) -> [Vec3; 3] {
    let mut out = raw;
    let relay_clear = |p: Vec3, prev: &[Vec3]| -> bool {
        if p.x.abs() > arena_r - 2.0 || p.z.abs() > arena_r - 2.0 {
            return false;
        }
        if p.xz().length() < 10.5 {
            return false;
        }
        if !is_point_clear_of_slabs(Vec3::new(p.x, p.y - 0.85, p.z), 0.90, 1.70, slabs) {
            return false;
        }
        prev.iter().all(|&o| p.distance(o) >= 13.0)
    };

    let mut placed: Vec<Vec3> = Vec::with_capacity(3);
    for idx in 0..3 {
        let p = out[idx];
        if relay_clear(p, &placed) {
            placed.push(p);
            continue;
        }
        // Try nudging near preferred spot at the same elevation
        let mut fixed = None;
        'nudge: for &ring in &[1.2f32, 2.4, 3.8, 5.2] {
            for k in 0..8 {
                let ang = (k as f32) * std::f32::consts::FRAC_PI_4;
                let cand = Vec3::new(p.x + ang.cos() * ring, p.y, p.z + ang.sin() * ring);
                if relay_clear(cand, &placed) {
                    fixed = Some(cand);
                    break 'nudge;
                }
            }
        }
        // Try elevated deck hints if preferred was elevated
        if fixed.is_none() && p.y > 3.0 {
            for &es in elevated_spots {
                let cand = Vec3::new(es.x, es.y + 1.40, es.z);
                if relay_clear(cand, &placed) {
                    fixed = Some(cand);
                    break;
                }
            }
        }
        // Final deterministic ground ring scan
        if fixed.is_none() {
            'scan: for &rad in &[arena_r * 0.62, arena_r * 0.74, 13.5] {
                for k in 0..16 {
                    let ang = (k as f32) * (std::f32::consts::TAU / 16.0);
                    let gx = ang.cos() * rad;
                    let gz = ang.sin() * rad;
                    let gbase = Vec3::new(gx, 0.05, gz);
                    let cand = Vec3::new(gx, 1.65, gz);
                    if is_walkable_ground_spot(gbase, 0.90, 2.0, arena_r, slabs)
                        && relay_clear(cand, &placed)
                    {
                        fixed = Some(cand);
                        break 'scan;
                    }
                }
            }
        }
        let chosen = fixed.unwrap_or(p);
        out[idx] = chosen;
        placed.push(chosen);
    }
    out
}

/// Generates 20–32 verified open ground & aerial spawn anchors spanning ALL 4 quadrants
/// of the arena for dynamic mid-to-far enemy spawning (`>= 18m` from player's live position).
fn generate_spawn_anchors(
    arena_r: f32,
    depth: u32,
    symmetry: SymmetryMode,
    slabs: &[SlabSpec],
    elevated_spots: &[Vec3],
    rng: &mut Rng,
) -> Vec<(Vec3, bool)> {
    let target_total: usize = match depth {
        1 => 22,
        2 => 26,
        3 => 28,
        4 => 30,
        _ => 32,
    };
    let target_ground = target_total / 2 + (target_total % 2);
    let target_aerial = target_total - target_ground;

    let mut anchors: Vec<(Vec3, bool)> = Vec::with_capacity(target_total);
    let min_ground_sep = (arena_r * 0.22).clamp(4.2, 7.5);
    let min_aerial_sep = (arena_r * 0.24).clamp(4.8, 8.5);

    let far_same_kind = |pos: Vec3, aerial: bool, min_sep: f32, list: &[(Vec3, bool)]| -> bool {
        list.iter()
            .filter(|&&(_, a)| a == aerial)
            .all(|&(p, _)| p.distance(pos) >= min_sep)
    };

    // 1. Grounded floor anchors covering ALL 4 quadrants (outer + mid rings) + cardinal far edges.
    let outer = (arena_r - 3.6).max(12.0);
    let mid = (arena_r * 0.56).max(9.0);
    let inner = (arena_r * 0.36).max(6.8);

    let mut ground_candidates: Vec<Vec3> = vec![
        // 4 outer quadrant corners (maximize >= 18m coverage from ANY player location!)
        Vec3::new(outer * 0.82, 0.05, outer * 0.82),
        Vec3::new(-outer * 0.82, 0.05, outer * 0.82),
        Vec3::new(outer * 0.82, 0.05, -outer * 0.82),
        Vec3::new(-outer * 0.82, 0.05, -outer * 0.82),
        // 4 cardinal far ends
        Vec3::new(outer, 0.05, 0.0),
        Vec3::new(-outer, 0.05, 0.0),
        Vec3::new(0.0, 0.05, -outer),
        Vec3::new(0.0, 0.05, outer),
        // 8 mid-ring quadrant flanks (2 per quadrant)
        Vec3::new(outer * 0.88, 0.05, mid * 0.55),
        Vec3::new(-outer * 0.88, 0.05, -mid * 0.55),
        Vec3::new(outer * 0.88, 0.05, -mid * 0.55),
        Vec3::new(-outer * 0.88, 0.05, mid * 0.55),
        Vec3::new(mid * 0.58, 0.05, outer * 0.86),
        Vec3::new(-mid * 0.58, 0.05, -outer * 0.86),
        Vec3::new(mid * 0.58, 0.05, -outer * 0.86),
        Vec3::new(-mid * 0.58, 0.05, outer * 0.86),
        // 4 inner-mid quadrant lanes
        Vec3::new(inner, 0.05, mid),
        Vec3::new(-inner, 0.05, -mid),
        Vec3::new(mid, 0.05, -inner),
        Vec3::new(-mid, 0.05, inner),
    ];

    // Add up to 4 verified elevated solid deck anchors (rewards vertical combat on decks!)
    for &es in elevated_spots.iter().take(4) {
        ground_candidates.push(es);
    }

    let mut ground_count = 0usize;
    for cand in ground_candidates {
        if ground_count >= target_ground {
            break;
        }
        let jittered = if symmetry == SymmetryMode::Rotational180 || cand.y > 0.5 {
            cand
        } else {
            Vec3::new(
                cand.x + rng.range_f32(-0.8, 0.8),
                cand.y,
                cand.z + rng.range_f32(-0.8, 0.8),
            )
        };
        if let Some(valid) = find_clear_ground_near(jittered, 1.05, 2.2, arena_r, slabs) {
            if far_same_kind(valid, false, min_ground_sep, &anchors) {
                anchors.push((valid, false));
                ground_count += 1;
            }
        }
    }

    // Backfill grounded anchors if any tight geometry pruned candidates.
    let mut tries = 0;
    while ground_count < target_ground && tries < 180 {
        tries += 1;
        let ang = rng.range_f32(0.0, std::f32::consts::TAU);
        let rad = rng.range_f32(6.5, outer);
        let cand = Vec3::new(ang.cos() * rad, 0.05, ang.sin() * rad);
        let sep = if tries > 90 { 3.2 } else { min_ground_sep * 0.8 };
        if is_walkable_ground_spot(cand, 1.05, 2.2, arena_r, slabs)
            && far_same_kind(cand, false, sep, &anchors)
        {
            anchors.push((cand, false));
            ground_count += 1;
        }
    }

    // 2. Aerial Drone vantage anchors (y = 3.6..9.5) spanning ALL 4 quadrants & elevations.
    let (y_lo, y_hi) = match depth {
        1 => (3.9f32, 7.2f32),
        2 => (4.2, 8.2),
        3 => (4.4, 8.8),
        4 => (4.6, 9.2),
        _ => (4.8, 9.5),
    };
    let y_mid = (y_lo + y_hi) * 0.5;
    let air_outer = (arena_r - 4.2).max(11.5);
    let air_mid = (arena_r * 0.52).max(8.5);

    let aerial_candidates = [
        // 4 outer high quadrant vantage points
        Vec3::new(air_outer * 0.82, y_hi, air_outer * 0.82),
        Vec3::new(-air_outer * 0.82, y_hi, air_outer * 0.82),
        Vec3::new(air_outer * 0.82, y_hi, -air_outer * 0.82),
        Vec3::new(-air_outer * 0.82, y_hi, -air_outer * 0.82),
        // 4 cardinal far aerial overlooks
        Vec3::new(air_outer * 0.92, y_mid, 0.0),
        Vec3::new(-air_outer * 0.92, y_mid, 0.0),
        Vec3::new(0.0, y_mid, -air_outer * 0.92),
        Vec3::new(0.0, y_mid, air_outer * 0.92),
        // 4 mid-ring low/mid swoop vantages
        Vec3::new(air_mid, y_lo + 0.5, air_mid * 0.65),
        Vec3::new(-air_mid, y_lo + 0.5, -air_mid * 0.65),
        Vec3::new(air_mid, y_lo + 0.9, -air_mid * 0.65),
        Vec3::new(-air_mid, y_lo + 0.9, air_mid * 0.65),
        // 4 outer flank high vantages
        Vec3::new(air_outer * 0.55, y_hi - 0.5, -air_outer * 0.88),
        Vec3::new(-air_outer * 0.55, y_hi - 0.5, air_outer * 0.88),
        Vec3::new(-air_outer * 0.55, y_mid + 0.6, -air_outer * 0.88),
        Vec3::new(air_outer * 0.55, y_mid + 0.6, air_outer * 0.88),
    ];

    let mut aerial_count = 0usize;
    for cand in aerial_candidates {
        if aerial_count >= target_aerial {
            break;
        }
        let jittered = if symmetry == SymmetryMode::Rotational180 {
            cand
        } else {
            Vec3::new(
                cand.x + rng.range_f32(-0.9, 0.9),
                (cand.y + rng.range_f32(-0.4, 0.4)).clamp(3.6, 9.5),
                cand.z + rng.range_f32(-0.9, 0.9),
            )
        };
        if let Some(valid) = find_clear_aerial_near(jittered, 1.25, arena_r, slabs) {
            if far_same_kind(valid, true, min_aerial_sep, &anchors) {
                anchors.push((valid, true));
                aerial_count += 1;
            }
        }
    }

    tries = 0;
    while aerial_count < target_aerial && tries < 180 {
        tries += 1;
        let ang = rng.range_f32(0.0, std::f32::consts::TAU);
        let rad = rng.range_f32(6.0, air_outer);
        let y = rng.range_f32(y_lo, y_hi);
        let cand = Vec3::new(ang.cos() * rad, y, ang.sin() * rad);
        let sep = if tries > 90 { 3.5 } else { min_aerial_sep * 0.8 };
        if is_aerial_spot_clear(cand, 1.25, arena_r, slabs)
            && far_same_kind(cand, true, sep, &anchors)
        {
            anchors.push((cand, true));
            aerial_count += 1;
        }
    }

    anchors.truncate(32);
    anchors
}

/// Places all initial enemies at mid-to-far range (`>= 18.0m` from `player_spawns[0]`,
/// minimum `16.0m` fallback on compact Floor 1), biasing grounded enemies beneath weak-pillar
/// overhang collapse footprints while guaranteeing zero slab clipping!
fn generate_enemy_spawns(
    params: FloorGenParams,
    player_start: Vec3,
    slabs: &[SlabSpec],
    overhang_sites: &[Vec3],
    spawn_anchors: &[(Vec3, bool)],
    rng: &mut Rng,
) -> Vec<(Vec3, u8)> {
    let budget = params.enemy_budget as usize;
    if budget == 0 {
        return Vec::new();
    }

    // Escalating squad composition across Sectors 1..=5.
    let mut kinds: Vec<u8> = Vec::with_capacity(budget);
    for i in 0..budget {
        let k = match params.floor_depth {
            1 => if i % 2 == 0 { 0 } else { 1 }, // 3 Drones, 3 Stalkers
            2 => if i == budget - 1 { 2 } else if i % 3 == 0 { 0 } else { 1 },
            3 => if i >= budget - 2 { 2 } else if i % 2 == 0 { 0 } else { 1 },
            4 => if i >= budget - 3 { 2 } else if i % 3 == 0 { 0 } else { 1 },
            _ => if i >= budget - 4 { 2 } else if i % 3 == 0 { 0 } else { 1 },
        };
        kinds.push(k);
    }

    let r = params.radius_m;
    let primary_min_dist = if r <= 20.5 { 18.0f32 } else { 18.5f32 };
    let fallback_min_dist = if r <= 20.5 { 16.0f32 } else { 18.0f32 };

    // Build overhang drop footprint slots (offset ~2.0m from weak pillar center so enemies stand
    // under the hanging ceiling slab without ever clipping into the pillar itself!).
    let mut far_overhang_slots: Vec<Vec3> = Vec::new();
    for &site in overhang_sites {
        for &ang in &[0.0f32, 1.57, 3.14, 4.71] {
            let cand = Vec3::new(site.x + ang.cos() * 2.05, 0.05, site.z + ang.sin() * 2.05);
            if (cand.xz() - player_start.xz()).length() >= primary_min_dist
                && is_walkable_ground_spot(cand, 1.05, 2.2, r, slabs)
            {
                far_overhang_slots.push(cand);
                break;
            }
        }
    }

    let mut enemy_spawns: Vec<(Vec3, u8)> = Vec::with_capacity(budget);
    let mut overhang_idx = 0usize;

    let well_spaced = |pos: Vec3, placed: &[(Vec3, u8)], min_sep: f32| -> bool {
        placed.iter().all(|&(p, _)| p.distance(pos) >= min_sep)
    };

    for &kind in &kinds {
        let is_drone = kind == 0;
        let mut chosen: Option<Vec3> = None;

        // Pass 1: Bias grounded enemies under far overhang collapse zones!
        if !is_drone {
            while overhang_idx < far_overhang_slots.len() {
                let slot = far_overhang_slots[overhang_idx];
                overhang_idx += 1;
                if well_spaced(slot, &enemy_spawns, 2.6) {
                    chosen = Some(slot);
                    break;
                }
            }
        }

        // Pass 2: Pull from verified far spawn_anchors matching grounded/aerial type.
        if chosen.is_none() {
            for &min_d in &[primary_min_dist, fallback_min_dist] {
                for &(apos, is_air) in spawn_anchors {
                    if is_air != is_drone {
                        continue;
                    }
                    // Keep initial grounded spawns on y = 0.05 floor so enemies hold clean footing.
                    if !is_drone && apos.y > 0.25 {
                        continue;
                    }
                    let pos = if is_drone {
                        Vec3::new(apos.x, apos.y.clamp(3.8, 8.8), apos.z)
                    } else {
                        apos
                    };
                    if pos.distance(player_start) >= min_d
                        && well_spaced(pos, &enemy_spawns, 2.8)
                        && (if is_drone {
                            is_aerial_spot_clear(pos, 1.20, r, slabs)
                        } else {
                            is_walkable_ground_spot(pos, 1.05, 2.2, r, slabs)
                        })
                    {
                        chosen = Some(pos);
                        break;
                    }
                }
                if chosen.is_some() {
                    break;
                }
            }
        }

        // Pass 3: Deterministic far-hemisphere arena sampling fallback.
        if chosen.is_none() {
            'fallback: for &min_d in &[primary_min_dist, fallback_min_dist] {
                for _ in 0..160 {
                    let x = rng.range_f32(-(r - 2.8), r - 2.8);
                    let z = rng.range_f32(-(r - 2.8), r - 2.8);
                    let pos = if is_drone {
                        Vec3::new(x, rng.range_f32(3.8, 8.6), z)
                    } else {
                        Vec3::new(x, 0.05, z)
                    };
                    if pos.distance(player_start) < min_d || !well_spaced(pos, &enemy_spawns, 2.4) {
                        continue;
                    }
                    let ok = if is_drone {
                        is_aerial_spot_clear(pos, 1.20, r, slabs)
                    } else {
                        is_walkable_ground_spot(pos, 1.05, 2.2, r, slabs)
                    };
                    if ok {
                        chosen = Some(pos);
                        break 'fallback;
                    }
                }
            }
        }

        if let Some(pos) = chosen {
            enemy_spawns.push((pos, kind));
        }
    }

    enemy_spawns
}

pub fn generate_floor(params: FloorGenParams) -> FloorBlueprint {
    let mut rng = Rng::from_seed(
        params
            .seed
            .wrapping_add((params.floor_depth as u64).wrapping_mul(0x9E37_79B9)),
    );
    let r = params.radius_m;

    let (sector_name, builder, raw_relays, raw_player_spawns, raw_barrels, raw_rubble, skylight_dir) =
        if params.symmetry == SymmetryMode::Rotational180 {
            let (b, rel, ps, bar, rub, sun) = build_sector_duel_mirror_vault(r, params.seed);
            ("SECTOR DUEL // MIRROR VAULT", b, rel, ps, bar, rub, sun)
        } else {
            match params.floor_depth.clamp(1, MAX_SOLO_FLOORS) {
                1 => {
                    let (b, rel, ps, bar, rub, sun) = build_sector_01_intake_atrium(r, &mut rng);
                    ("SECTOR 01 // INTAKE ATRIUM", b, rel, ps, bar, rub, sun)
                }
                2 => {
                    let (b, rel, ps, bar, rub, sun) =
                        build_sector_02_turbine_corridors(r, &mut rng);
                    ("SECTOR 02 // TURBINE CORRIDORS", b, rel, ps, bar, rub, sun)
                }
                3 => {
                    let (b, rel, ps, bar, rub, sun) =
                        build_sector_03_crucible_foundry(r, &mut rng);
                    ("SECTOR 03 // CRUCIBLE FOUNDRY", b, rel, ps, bar, rub, sun)
                }
                4 => {
                    let (b, rel, ps, bar, rub, sun) =
                        build_sector_04_monolith_labyrinth(r, &mut rng);
                    ("SECTOR 04 // MONOLITH LABYRINTH", b, rel, ps, bar, rub, sun)
                }
                5 => {
                    let (b, rel, ps, bar, rub, sun) =
                        build_sector_05_abyssal_citadel(r, &mut rng);
                    ("SECTOR 05 // ABYSSAL CITADEL", b, rel, ps, bar, rub, sun)
                }
                6 => {
                    let (b, rel, ps, bar, rub, sun) =
                        build_sector_06_reactor_ziggurat(r, &mut rng);
                    ("SECTOR 06 // REACTOR ZIGGURAT", b, rel, ps, bar, rub, sun)
                }
                7 => {
                    let (b, rel, ps, bar, rub, sun) =
                        build_sector_07_hanging_aqueduct(r, &mut rng);
                    ("SECTOR 07 // HANGING AQUEDUCT", b, rel, ps, bar, rub, sun)
                }
                _ => {
                    let (b, rel, ps, bar, rub, sun) =
                        build_sector_08_brutalist_panopticon(r, &mut rng);
                    ("SECTOR 08 // BRUTALIST PANOPTICON", b, rel, ps, bar, rub, sun)
                }
            }
        };

    let max_height = builder.wall_h;
    let slabs = builder.slabs;
    let support_edges = builder.edges;
    let overhang_sites = builder.overhang_sites;
    let elevated_deck_spots = builder.elevated_deck_spots;

    // Verify player spawns clear of every slab & wall.
    let player_spawns = [
        find_clear_ground_near(raw_player_spawns[0], 0.80, 2.1, r, &slabs)
            .unwrap_or(raw_player_spawns[0]),
        find_clear_ground_near(raw_player_spawns[1], 0.80, 2.1, r, &slabs)
            .unwrap_or(raw_player_spawns[1]),
    ];

    // Verify & finalize 3 Core Relays.
    let relay_positions = finalize_relays(raw_relays, r, &slabs, &elevated_deck_spots);

    // Verify barrels clear of slabs (keep symmetric pairs intact in Duel mode).
    let mut barrel_positions = Vec::with_capacity(raw_barrels.len());
    for bp in raw_barrels {
        let base = Vec3::new(bp.x, 0.05, bp.z);
        if let Some(clear) = find_clear_ground_near(base, 0.78, 1.55, r, &slabs) {
            if clear.distance(player_spawns[0]) >= 3.5 && clear.distance(player_spawns[1]) >= 3.5 {
                barrel_positions.push(Vec3::new(clear.x, 0.75, clear.z));
            }
        }
    }

    // Verify loose kickable rubble clear of slabs.
    let mut rubble_spawns = Vec::with_capacity(raw_rubble.len());
    for rp in raw_rubble {
        let base = Vec3::new(rp.x, 0.05, rp.z);
        if let Some(clear) = find_clear_ground_near(base, 0.62, 0.95, r, &slabs) {
            if clear.distance(player_spawns[0]) >= 2.2 {
                rubble_spawns.push(Vec3::new(clear.x, 0.45, clear.z));
            }
        }
    }

    // Generate 22–32 verified open ground & aerial spawn anchors spanning ALL 4 quadrants.
    let spawn_anchors = generate_spawn_anchors(
        r,
        params.floor_depth.clamp(1, 5),
        params.symmetry,
        &slabs,
        &elevated_deck_spots,
        &mut rng,
    );

    // Place all initial enemies at mid-to-far range, zero clipping!
    let enemy_spawns = generate_enemy_spawns(
        params,
        player_spawns[0],
        &slabs,
        &overhang_sites,
        &spawn_anchors,
        &mut rng,
    );

    FloorBlueprint {
        seed: params.seed,
        sector_name,
        slabs,
        support_edges,
        relay_positions,
        player_spawns,
        enemy_spawns,
        spawn_anchors,
        rubble_spawns,
        barrel_positions,
        skylight_dir,
        shaft_floor_y: -1.5,
        arena_radius: r,
        max_height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn verify_all_grounded_local(bp: &FloorBlueprint) -> bool {
        let n = bp.slabs.len();
        let mut supports = vec![Vec::<usize>::new(); n];
        for &(b, a) in &bp.support_edges {
            let bi = b as usize;
            let ai = a as usize;
            if bi < n && ai < n && bi != ai {
                supports[bi].push(ai);
            }
        }
        let mut reachable = vec![false; n];
        let mut q = VecDeque::new();
        for (i, s) in bp.slabs.iter().enumerate() {
            if matches!(s.role, ROLE_FOUNDATION | ROLE_LOAD_PILLAR | ROLE_OUTER_WALL) {
                reachable[i] = true;
                q.push_back(i);
            }
        }
        while let Some(cur) = q.pop_front() {
            for &up in &supports[cur] {
                if !reachable[up] {
                    reachable[up] = true;
                    q.push_back(up);
                }
            }
        }
        reachable.iter().all(|&ok| ok)
    }

    fn verify_blueprint_invariants(bp: &FloorBlueprint, expected_enemies: usize, label: &str) {
        assert!(
            verify_all_grounded_local(bp),
            "{label}: ungrounded slab detected"
        );
        assert!(
            bp.slabs.len() >= 85 && bp.slabs.len() <= 450,
            "{label}: slab count {} out of target range 85..=450",
            bp.slabs.len()
        );
        let weak_pillars = bp.slabs.iter().filter(|s| s.role == ROLE_WEAK_PILLAR).count();
        assert!(
            weak_pillars >= 6,
            "{label}: expected >= 6 weak pillars, got {weak_pillars}"
        );

        // Strict central elevator shaft invariant
        let shaft = Aabb::new(Vec3::new(-2.9, -1.0, -2.9), Vec3::new(2.9, 14.0, 2.9));
        let shaft_full = Aabb::new(Vec3::new(-2.9, -23.5, -2.9), Vec3::new(2.9, bp.max_height + 2.0, 2.9));
        for (i, s) in bp.slabs.iter().enumerate() {
            assert!(
                !s.bounds.intersects(shaft) && !s.bounds.intersects(shaft_full),
                "{label}: slab {i} ({:?}) intersects central elevator shaft!",
                s.bounds
            );
        }

        // Verify I1: clear 4m cardinal egress routes around central elevator shaft
        let egress_boxes = [
            Aabb::new(Vec3::new(-2.0, 0.05, 3.1), Vec3::new(2.0, 2.5, 7.1)),
            Aabb::new(Vec3::new(-2.0, 0.05, -7.1), Vec3::new(2.0, 2.5, -3.1)),
            Aabb::new(Vec3::new(3.1, 0.05, -2.0), Vec3::new(7.1, 2.5, 2.0)),
            Aabb::new(Vec3::new(-7.1, 0.05, -2.0), Vec3::new(-3.1, 2.5, 2.0)),
        ];
        for (ei, eb) in egress_boxes.iter().enumerate() {
            for (si, s) in bp.slabs.iter().enumerate() {
                assert!(
                    !s.bounds.intersects(*eb),
                    "{label}: slab {si} blocks cardinal egress route {ei} around shaft"
                );
            }
        }

        // Verify every weak pillar supports >= 1 overhead slab that detaches when pillar shatters!
        let n = bp.slabs.len();
        let mut supports = vec![Vec::<usize>::new(); n];
        for &(b, a) in &bp.support_edges {
            supports[b as usize].push(a as usize);
        }
        for (i, s) in bp.slabs.iter().enumerate() {
            if s.role == ROLE_WEAK_PILLAR {
                let mut reachable = vec![false; n];
                let mut q = VecDeque::new();
                for (j, sj) in bp.slabs.iter().enumerate() {
                    if j != i && matches!(sj.role, ROLE_FOUNDATION | ROLE_LOAD_PILLAR | ROLE_OUTER_WALL) {
                        reachable[j] = true;
                        q.push_back(j);
                    }
                }
                while let Some(cur) = q.pop_front() {
                    for &up in &supports[cur] {
                        if up != i && !reachable[up] {
                            reachable[up] = true;
                            q.push_back(up);
                        }
                    }
                }
                let detached = (0..n).filter(|&j| j != i && !reachable[j]).count();
                assert!(
                    detached >= 1,
                    "{label}: shattering weak pillar {i} detaches 0 slabs"
                );
            }
        }

        // Player spawns unobstructed
        for (pi, &ps) in bp.player_spawns.iter().enumerate() {
            assert!(
                is_walkable_ground_spot(ps, 0.70, 2.0, bp.arena_radius, &bp.slabs),
                "{label}: player_spawn[{pi}] {ps:?} obstructed or unsupported"
            );
        }

        // 3 Relays: clear of shaft >= 10.5m, spaced >= 13.0m apart, clear of slabs, >= 2 elevated
        let mut elevated_relays = 0;
        for i in 0..3 {
            let rp = bp.relay_positions[i];
            assert!(
                rp.xz().length() >= 10.5,
                "{label}: relay[{i}] too close to shaft: {:.2}",
                rp.xz().length()
            );
            assert!(
                is_point_clear_of_slabs(Vec3::new(rp.x, rp.y - 0.85, rp.z), 0.85, 1.65, &bp.slabs),
                "{label}: relay[{i}] {rp:?} clips slab"
            );
            if rp.y > 4.0 {
                elevated_relays += 1;
            }
            for j in (i + 1)..3 {
                let d = rp.distance(bp.relay_positions[j]);
                assert!(
                    d >= 13.0,
                    "{label}: relays {i} & {j} too close ({d:.2}m < 13.0m)"
                );
            }
        }
        assert!(
            elevated_relays >= 1,
            "{label}: expected >= 1 elevated relay"
        );

        // Spawn anchors: 16..=32 points, all clear, spanning all 4 quadrants, both grounded & aerial
        assert!(
            (16..=32).contains(&bp.spawn_anchors.len()),
            "{label}: spawn_anchors len {} outside 16..=32",
            bp.spawn_anchors.len()
        );
        let mut quad_seen = [false; 4];
        let mut ground_anchors = 0;
        let mut air_anchors = 0;
        for &(ap, is_air) in &bp.spawn_anchors {
            if is_air {
                air_anchors += 1;
                assert!(
                    (3.55..=9.6).contains(&ap.y),
                    "{label}: aerial anchor y={:.2} out of 3.6..9.5",
                    ap.y
                );
                assert!(
                    is_aerial_spot_clear(ap, 1.0, bp.arena_radius, &bp.slabs),
                    "{label}: aerial anchor {ap:?} clips slab"
                );
            } else {
                ground_anchors += 1;
                assert!(
                    is_walkable_ground_spot(ap, 0.95, 2.0, bp.arena_radius, &bp.slabs),
                    "{label}: grounded anchor {ap:?} clips slab or unsupported"
                );
            }
            let qi = (if ap.x >= 0.0 { 1 } else { 0 }) + (if ap.z >= 0.0 { 2 } else { 0 });
            quad_seen[qi] = true;
        }
        assert!(
            quad_seen.iter().all(|&q| q),
            "{label}: spawn anchors missing quadrant(s): {quad_seen:?}"
        );
        assert!(
            ground_anchors >= 8 && air_anchors >= 8,
            "{label}: imbalanced anchors (ground={ground_anchors}, air={air_anchors})"
        );
        // Verify dynamic mid-to-far (>= 18m) spawn availability from diverse live player positions
        let probe_r = (bp.arena_radius - 5.5).max(12.0);
        let probes = [
            bp.player_spawns[0],
            Vec3::new(4.5, 0.05, 4.5),
            Vec3::new(-4.5, 0.05, -4.5),
            Vec3::new(probe_r, 0.05, 0.0),
            Vec3::new(0.0, 0.05, -probe_r),
        ];
        for p in probes {
            let far_g = bp.spawn_anchors.iter().filter(|&&(ap, a)| !a && ap.distance(p) >= 18.0).count();
            let far_a = bp.spawn_anchors.iter().filter(|&&(ap, a)| a && ap.distance(p) >= 18.0).count();
            assert!(
                far_g >= 2 && far_a >= 2,
                "{label}: insufficient >=18m spawn anchors from probe {p:?} (ground={far_g}, air={far_a})"
            );
        }

        // Enemies: exact count, mid-to-far range, zero clipping
        assert_eq!(
            bp.enemy_spawns.len(),
            expected_enemies,
            "{label}: enemy_spawns count mismatch"
        );
        let min_enemy_d = if bp.arena_radius <= 20.5 { 15.5 } else { 18.0 };
        for &(ep, kind) in &bp.enemy_spawns {
            let d = ep.distance(bp.player_spawns[0]);
            assert!(
                d >= min_enemy_d,
                "{label}: enemy {ep:?} too close to player_spawns[0] ({d:.2}m < {min_enemy_d}m)"
            );
            if kind == 0 {
                assert!(
                    (3.75..=8.85).contains(&ep.y),
                    "{label}: drone spawn y={:.2} outside 3.8..8.8",
                    ep.y
                );
                assert!(
                    is_aerial_spot_clear(ep, 1.0, bp.arena_radius, &bp.slabs),
                    "{label}: drone {ep:?} clips slab"
                );
            } else {
                assert!(
                    is_walkable_ground_spot(ep, 0.95, 2.0, bp.arena_radius, &bp.slabs),
                    "{label}: grounded enemy {ep:?} clips slab"
                );
            }
        }

        // Barrels and rubble unobstructed
        for &bpos in &bp.barrel_positions {
            assert!(
                is_point_clear_of_slabs(Vec3::new(bpos.x, 0.05, bpos.z), 0.70, 1.45, &bp.slabs),
                "{label}: barrel {bpos:?} clips slab"
            );
        }
        for &rpos in &bp.rubble_spawns {
            assert!(
                is_point_clear_of_slabs(Vec3::new(rpos.x, 0.05, rpos.z), 0.55, 0.85, &bp.slabs),
                "{label}: rubble {rpos:?} clips slab"
            );
        }
    }

    #[test]
    fn all_eight_solo_sectors_daily_and_duel_pass_all_invariants() {
        for depth in 1..=MAX_SOLO_FLOORS {
            for seed in 1..=12u64 {
                let params = FloorGenParams::for_solo(seed * 7919 + depth as u64, depth);
                let bp = generate_floor(params);
                let expected_name = match depth {
                    1 => "SECTOR 01 // INTAKE ATRIUM",
                    2 => "SECTOR 02 // TURBINE CORRIDORS",
                    3 => "SECTOR 03 // CRUCIBLE FOUNDRY",
                    4 => "SECTOR 04 // MONOLITH LABYRINTH",
                    5 => "SECTOR 05 // ABYSSAL CITADEL",
                    6 => "SECTOR 06 // REACTOR ZIGGURAT",
                    7 => "SECTOR 07 // HANGING AQUEDUCT",
                    _ => "SECTOR 08 // BRUTALIST PANOPTICON",
                };
                assert_eq!(bp.sector_name, expected_name);
                verify_blueprint_invariants(
                    &bp,
                    params.enemy_budget as usize,
                    &format!("Solo F{depth} seed={seed}"),
                );
            }
        }

        // Daily seeds covering complex Sectors 3..=8
        let mut daily_seen = std::collections::HashSet::new();
        for seed in 1..=40u64 {
            let params = FloorGenParams::for_daily(seed * 104_729 + seed);
            assert!(COMPLEX_SECTORS.contains(&params.floor_depth));
            daily_seen.insert(params.floor_depth);
            let bp = generate_floor(params);
            assert!(bp.arena_radius >= 29.5);
            verify_blueprint_invariants(&bp, params.enemy_budget as usize, &format!("Daily seed={seed}"));
        }
        assert!(daily_seen.len() >= 5, "Daily should cover diverse complex sectors: {daily_seen:?}");

        // Duel vs Mimic seeds covering complex Sectors 3..=8
        let mut mimic_seen = std::collections::HashSet::new();
        for seed in 1..=40u64 {
            let params = FloorGenParams::for_duel_mimic(seed * 91_813 + seed);
            assert!(COMPLEX_SECTORS.contains(&params.floor_depth));
            mimic_seen.insert(params.floor_depth);
            let bp = generate_floor(params);
            assert!(bp.arena_radius >= 29.5);
            verify_blueprint_invariants(&bp, 0, &format!("DuelMimic seed={seed}"));
        }
        assert!(mimic_seen.len() >= 5, "DuelMimic should cover diverse complex sectors: {mimic_seen:?}");

        // Online Duel seeds + strict 180-degree rotational symmetry check on slabs
        for seed in 1..=10u64 {
            let params = FloorGenParams::for_duel(seed * 31337);
            let bp = generate_floor(params);
            assert_eq!(bp.sector_name, "SECTOR DUEL // MIRROR VAULT");
            assert_eq!(bp.max_height, 18.0);
            verify_blueprint_invariants(&bp, 0, &format!("Duel seed={seed}"));
            // Every slab must have a 180-degree rotated twin (or be self-symmetric around origin)!
            for (idx, s) in bp.slabs.iter().enumerate() {
                let rot_min = Vec3::new(-s.bounds.max.x, s.bounds.min.y, -s.bounds.max.z);
                let rot_max = Vec3::new(-s.bounds.min.x, s.bounds.max.y, -s.bounds.min.z);
                let has_twin = bp.slabs.iter().any(|o| {
                    o.role == s.role
                        && (o.bounds.min - rot_min).length() < 0.02
                        && (o.bounds.max - rot_max).length() < 0.02
                });
                assert!(
                    has_twin,
                    "Duel slab {idx} lacks 180-degree symmetric twin: {:?}",
                    s.bounds
                );
            }
            for &bpos in &bp.barrel_positions {
                let mir = Vec3::new(-bpos.x, bpos.y, -bpos.z);
                assert!(
                    bp.barrel_positions.iter().any(|&o| (o - mir).length() < 0.05),
                    "Duel barrel {bpos:?} lacks 180-degree symmetric twin"
                );
            }
            for &rpos in &bp.rubble_spawns {
                let mir = Vec3::new(-rpos.x, rpos.y, -rpos.z);
                assert!(
                    bp.rubble_spawns.iter().any(|&o| (o - mir).length() < 0.05),
                    "Duel rubble {rpos:?} lacks 180-degree symmetric twin"
                );
            }
        }
    }

    #[test]
    fn report_sector_metrics() {
        for depth in 1..=5u32 {
            let bp = generate_floor(FloorGenParams::for_solo(42, depth));
            let weak = bp.slabs.iter().filter(|s| s.role == ROLE_WEAK_PILLAR).count();
            let g_anc = bp.spawn_anchors.iter().filter(|&&(_, a)| !a).count();
            let a_anc = bp.spawn_anchors.iter().filter(|&&(_, a)| a).count();
            eprintln!(
                "F{depth} | {} | r={:.1} | h={:.1} | slabs={} | weak_pillars={} | enemies={} | anchors={} (g={},a={}) | barrels={} | rubble={}",
                bp.sector_name,
                bp.arena_radius,
                bp.max_height,
                bp.slabs.len(),
                weak,
                bp.enemy_spawns.len(),
                bp.spawn_anchors.len(),
                g_anc,
                a_anc,
                bp.barrel_positions.len(),
                bp.rubble_spawns.len(),
            );
        }
        let duel = generate_floor(FloorGenParams::for_duel(42));
        let weak = duel.slabs.iter().filter(|s| s.role == ROLE_WEAK_PILLAR).count();
        let g_anc = duel.spawn_anchors.iter().filter(|&&(_, a)| !a).count();
        let a_anc = duel.spawn_anchors.iter().filter(|&&(_, a)| a).count();
        eprintln!(
            "DUEL | {} | r={:.1} | h={:.1} | slabs={} | weak_pillars={} | enemies={} | anchors={} (g={},a={}) | barrels={} | rubble={}",
            duel.sector_name,
            duel.arena_radius,
            duel.max_height,
            duel.slabs.len(),
            weak,
            duel.enemy_spawns.len(),
            duel.spawn_anchors.len(),
            g_anc,
            a_anc,
            duel.barrel_positions.len(),
            duel.rubble_spawns.len(),
        );
    }
}
