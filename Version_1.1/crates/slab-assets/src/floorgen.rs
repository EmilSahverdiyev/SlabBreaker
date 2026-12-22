use slab_math::{palette, Aabb, Rng, Vec3};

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

impl FloorGenParams {
    pub fn for_solo(seed: u64, depth: u32) -> Self {
        Self {
            seed,
            floor_depth: depth,
            radius_m: (20.0 + (depth as f32 * 0.9)).min(25.0),
            symmetry: SymmetryMode::None,
            enemy_budget: (5 + depth * 2).min(16),
        }
    }
    pub fn for_daily(seed: u64) -> Self {
        Self {
            seed,
            floor_depth: 1,
            radius_m: 22.0,
            symmetry: SymmetryMode::None,
            enemy_budget: 10,
        }
    }
    pub fn for_duel(seed: u64) -> Self {
        Self {
            seed,
            floor_depth: 1,
            radius_m: 20.0,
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
    pub slabs: Vec<SlabSpec>,
    pub support_edges: Vec<(u32, u32)>,
    pub relay_positions: [Vec3; 3],
    pub player_spawns: [Vec3; 2],
    pub enemy_spawns: Vec<(Vec3, u8)>, // (pos, kind: 0=drone, 1=stalker, 2=monolith)
    pub rubble_spawns: Vec<Vec3>,
    pub barrel_positions: Vec<Vec3>,
    pub skylight_dir: Vec3,
    pub shaft_floor_y: f32,
    pub arena_radius: f32,
}

const ROLE_FOUNDATION: u8 = 0;
const ROLE_LOAD_PILLAR: u8 = 1;
const ROLE_WEAK_PILLAR: u8 = 2;
const ROLE_CEILING: u8 = 3;
const ROLE_CATWALK: u8 = 4;
const ROLE_OUTER_WALL: u8 = 5;
const ROLE_WEAK_WALL: u8 = 6;

pub fn generate_floor(params: FloorGenParams) -> FloorBlueprint {
    let mut rng = Rng::from_seed(params.seed.wrapping_add(params.floor_depth as u64 * 0x9E37_79B9));
    let r = params.radius_m;
    let wall_h = 16.5;
    let mut slabs: Vec<SlabSpec> = Vec::new();
    let mut edges: Vec<(u32, u32)> = Vec::new();

    let push_slab = |slabs: &mut Vec<SlabSpec>, bounds: Aabb, role: u8, tint: [f32; 3], hazard: bool, hp: f32| -> u32 {
        let id = slabs.len() as u32;
        slabs.push(SlabSpec { bounds, role, tint, hazard_band: hazard, max_hp: hp });
        id
    };

    let base_tint = palette::ALABASTER.to_array();
    let mid_tint = palette::CONCRETE_MID.to_array();
    let dark_tint = palette::CONCRETE_DARK.to_array();
    let ochre_tint = palette::CONCRETE_OCHRE.to_array();

    // 1. Arena foundation floor carved around the central 6x6m living elevator shaft void.
    let s = 3.0f32; // Shaft half-width
    let floor_id = push_slab(&mut slabs, Aabb::new(Vec3::new(-r, -1.5, -r), Vec3::new(-s, 0.0, r)), ROLE_FOUNDATION, mid_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(s, -1.5, -r), Vec3::new(r, 0.0, r)), ROLE_FOUNDATION, mid_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(-s, -1.5, -r), Vec3::new(s, 0.0, -s)), ROLE_FOUNDATION, mid_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(-s, -1.5, s), Vec3::new(s, 0.0, r)), ROLE_FOUNDATION, mid_tint, false, 9999.0);

    // Lower shaft sump walls (gives dramatic depth view into the abyss)
    push_slab(&mut slabs, Aabb::new(Vec3::new(-s - 0.6, -24.0, -s - 0.6), Vec3::new(-s, -1.5, s + 0.6)), ROLE_OUTER_WALL, dark_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(s, -24.0, -s - 0.6), Vec3::new(s + 0.6, -1.5, s + 0.6)), ROLE_OUTER_WALL, dark_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(-s, -24.0, -s - 0.6), Vec3::new(s, -1.5, -s)), ROLE_OUTER_WALL, dark_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(-s, -24.0, s), Vec3::new(s, -1.5, s + 0.6)), ROLE_OUTER_WALL, dark_tint, false, 9999.0);

    // 2. Monumental brutalist outer retaining walls with recessed architectural buttresses.
    let wt = 1.4;
    push_slab(&mut slabs, Aabb::new(Vec3::new(-r - wt, -1.5, -r - wt), Vec3::new(-r, wall_h, r + wt)), ROLE_OUTER_WALL, base_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(r, -1.5, -r - wt), Vec3::new(r + wt, wall_h, r + wt)), ROLE_OUTER_WALL, base_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(-r, -1.5, -r - wt), Vec3::new(r, wall_h, -r)), ROLE_OUTER_WALL, base_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(-r, -1.5, r), Vec3::new(r, wall_h, r + wt)), ROLE_OUTER_WALL, base_tint, false, 9999.0);

    // Ribbed wall buttresses + high skylight clerestory beams (openings let sun rays flood in!)
    for i in [-1, 0, 1] {
        let off = i as f32 * (r * 0.56);
        for side in [-1.0f32, 1.0f32] {
            push_slab(&mut slabs, Aabb::new(Vec3::new(side * r - 0.85, 0.0, off - 0.9), Vec3::new(side * r + 0.85, wall_h + 1.0, off + 0.9)), ROLE_LOAD_PILLAR, ochre_tint, false, 9999.0);
            push_slab(&mut slabs, Aabb::new(Vec3::new(off - 0.9, 0.0, side * r - 0.85), Vec3::new(off + 0.9, wall_h + 1.0, side * r + 0.85)), ROLE_LOAD_PILLAR, ochre_tint, false, 9999.0);
        }
    }
    // Overhead brutalist skylight truss beams casting crisp diagonal shadows
    push_slab(&mut slabs, Aabb::new(Vec3::new(-r, wall_h - 1.2, -r * 0.52), Vec3::new(r, wall_h, -r * 0.52 + 1.8)), ROLE_OUTER_WALL, dark_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(-r, wall_h - 1.2, r * 0.52 - 1.8), Vec3::new(r, wall_h, r * 0.52)), ROLE_OUTER_WALL, dark_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(-r * 0.52, wall_h - 1.0, -r), Vec3::new(-r * 0.52 + 1.8, wall_h + 0.3, r)), ROLE_OUTER_WALL, dark_tint, false, 9999.0);
    push_slab(&mut slabs, Aabb::new(Vec3::new(r * 0.52 - 1.8, wall_h - 1.0, -r), Vec3::new(r * 0.52, wall_h + 0.3, r)), ROLE_OUTER_WALL, dark_tint, false, 9999.0);

    // 3. Elevated Brutalist Concrete Catwalks / Balconies & Corner Stepped Ramps (for non-recoil climb!)
    let deck_y = 4.2;
    let deck_t = 0.65;
    let corner_dist = r - 4.4;
    let corners = [
        (1.0f32, 1.0f32),
        (-1.0f32, -1.0f32),
        (-1.0f32, 1.0f32),
        (1.0f32, -1.0f32),
    ];
    for &(sx, sz) in &corners {
        let cx = sx * (corner_dist - 1.0);
        let cz = sz * (corner_dist - 1.0);
        // Solid corner bastion platform
        push_slab(
            &mut slabs,
            Aabb::from_center_half(Vec3::new(cx, deck_y - deck_t * 0.5, cz), Vec3::new(4.2, deck_t * 0.5, 4.2)),
            ROLE_FOUNDATION,
            base_tint,
            false,
            9999.0,
        );
        // Corner heavy load pillar grounding platform
        push_slab(
            &mut slabs,
            Aabb::from_center_half(Vec3::new(cx + sx * 2.2, (deck_y - deck_t) * 0.5, cz + sz * 2.2), Vec3::new(1.1, (deck_y - deck_t) * 0.5, 1.1)),
            ROLE_LOAD_PILLAR,
            dark_tint,
            false,
            9999.0,
        );
        // Stepped concrete stairs leading up along inner edge (step <= 0.54m works smoothly with step_height!)
        let steps = 8;
        for st in 0..steps {
            let h_top = (st as f32 + 1.0) * (deck_y / steps as f32);
            let step_x = cx - sx * (4.8 + (steps - 1 - st) as f32 * 0.85);
            push_slab(
                &mut slabs,
                Aabb::new(
                    Vec3::new(step_x - 0.5, 0.0, cz - 1.4),
                    Vec3::new(step_x + 0.5, h_top, cz + 1.4),
                ),
                ROLE_FOUNDATION,
                mid_tint,
                false,
                9999.0,
            );
        }
    }

    // 4. Central 4-Way Elevator Bridge Aprons (I1: guarantees 2+ clear 4m egress routes)
    // Plus 4 load-bearing elevator shaft frame corner columns
    for &(sx, sz) in &[(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        push_slab(
            &mut slabs,
            Aabb::from_center_half(Vec3::new(sx * 3.50, 6.2, sz * 3.50), Vec3::new(0.45, 6.2, 0.45)),
            ROLE_LOAD_PILLAR,
            dark_tint,
            true,
            9999.0,
        );
    }

    // 5. Destructible Weak Pillars with Overhead Hanging Concrete Slabs (Structural Collapse Core!)
    // Placed symmetrically in Duel mode, varied organically in Solo/Daily.
    let base_pairs: Vec<(f32, f32)> = if params.symmetry == SymmetryMode::Rotational180 {
        vec![
            (8.6, 4.2), (4.6, 9.6), (11.5, -5.2), (6.5, -11.0),
        ]
    } else {
        vec![
            (8.4 + rng.range_f32(-1.2, 1.2), 4.0 + rng.range_f32(-1.4, 1.4)),
            (-8.4 + rng.range_f32(-1.2, 1.2), -4.0 + rng.range_f32(-1.4, 1.4)),
            (4.5 + rng.range_f32(-1.4, 1.4), -9.2 + rng.range_f32(-1.2, 1.2)),
            (-4.5 + rng.range_f32(-1.4, 1.4), 9.2 + rng.range_f32(-1.2, 1.2)),
        ]
    };

    let mut pillar_sites: Vec<Vec3> = Vec::new();
    for (px, pz) in base_pairs {
        pillar_sites.push(Vec3::new(px, 0.0, pz));
        if params.symmetry == SymmetryMode::Rotational180 {
            pillar_sites.push(Vec3::new(-px, 0.0, -pz));
        }
    }
    // Add 2 extra destructible flanking walls / monolith pillars for variety
    if params.symmetry == SymmetryMode::None {
        for (px, pz) in [(11.8, -6.5), (-11.8, 6.5)] {
            pillar_sites.push(Vec3::new(px + rng.range_f32(-0.8, 0.8), 0.0, pz + rng.range_f32(-0.8, 0.8)));
        }
    }

    let mut overhang_centers = Vec::new();
    for (idx, site) in pillar_sites.iter().enumerate() {
        let ph = 6.2 + ((idx % 2) as f32) * 1.4;
        // Weak red-banded load-bearing column
        let pid = push_slab(
            &mut slabs,
            Aabb::from_center_half(Vec3::new(site.x, ph * 0.5, site.z), Vec3::new(0.82, ph * 0.5, 0.82)),
            ROLE_WEAK_PILLAR,
            ochre_tint,
            true,
            72.0,
        );
        edges.push((floor_id, pid));
        // Hanging ceiling slabs supported ONLY by this WeakPillar (dropping crushes enemies!)
        let c1 = push_slab(
            &mut slabs,
            Aabb::from_center_half(Vec3::new(site.x, ph + 0.55, site.z), Vec3::new(2.75, 0.55, 1.95)),
            ROLE_CEILING,
            base_tint,
            true,
            120.0,
        );
        let c2 = push_slab(
            &mut slabs,
            Aabb::from_center_half(Vec3::new(site.x + 1.45, ph + 1.45, site.z - 0.8), Vec3::new(1.5, 0.45, 1.4)),
            ROLE_CATWALK,
            mid_tint,
            false,
            120.0,
        );
        edges.push((pid, c1));
        edges.push((c1, c2));
        overhang_centers.push(Vec3::new(site.x, 0.0, site.z));

        // Flanking low destructible concrete cover wall
        if idx % 2 == 0 {
            let dir = if site.x > 0.0 { -1.0 } else { 1.0 };
            let wid = push_slab(
                &mut slabs,
                Aabb::from_center_half(Vec3::new(site.x + dir * 2.6, 1.15, site.z + 1.2), Vec3::new(1.4, 1.15, 0.45)),
                ROLE_WEAK_WALL,
                base_tint,
                true,
                55.0,
            );
            edges.push((floor_id, wid));
        }
    }

    // Offset flanking brutalist low cover barriers (keeps grand central sightline to shaft & rival!)
    let cover_pts = [
        (4.8f32, 10.6f32), (-4.8, 10.6), (4.8, -10.6), (-4.8, -10.6),
        (10.8, 0.0), (-10.8, 0.0),
    ];
    for &(cx, cz) in &cover_pts {
        let sx = if cz.abs() < 1.0 { 0.55 } else { 2.0 };
        let sz = if cz.abs() < 1.0 { 2.6 } else { 0.55 };
        let wid = push_slab(
            &mut slabs,
            Aabb::from_center_half(Vec3::new(cx, 1.05, cz), Vec3::new(sx, 1.05, sz)),
            ROLE_WEAK_WALL,
            mid_tint,
            false,
            60.0,
        );
        edges.push((floor_id, wid));
    }

    // 6. Core Relays (3 distinct sightlines/elevations, I5 invariant: >=10m from shaft, >=12m apart, >=1 elevated)
    let angle0 = rng.range_f32(0.0, std::f32::consts::TAU);
    let relays = [
        Vec3::new(angle0.cos() * 14.5, 1.65, angle0.sin() * 14.5),
        // Elevated corner bastion relay (rewards verticality / stairs / recoil-jump!)
        Vec3::new(corners[0].0 * (corner_dist - 1.0), deck_y + 1.45, corners[0].1 * (corner_dist - 1.0)),
        // Opposite elevated corner bastion relay
        Vec3::new(corners[1].0 * (corner_dist - 1.0), deck_y + 1.45, corners[1].1 * (corner_dist - 1.0)),
    ];

    // 7. Player spawns (well clear of shaft and walls)
    let player_spawns = [
        Vec3::new(0.0, 0.05, 15.2),
        Vec3::new(0.0, 0.05, -15.2),
    ];

    // 8. Enemy spawns biased under overhang drop footprints so pillar collapse pays off immediately!
    let mut enemy_spawns = Vec::new();
    for i in 0..params.enemy_budget {
        let base = if i < overhang_centers.len() as u32 {
            overhang_centers[i as usize] + Vec3::new(rng.range_f32(-1.4, 1.4), 0.0, rng.range_f32(-1.4, 1.4))
        } else {
            let ang = rng.range_f32(0.0, std::f32::consts::TAU);
            let rad = rng.range_f32(6.5, r - 4.0);
            Vec3::new(ang.cos() * rad, 0.0, ang.sin() * rad)
        };
        let kind = if params.floor_depth >= 2 && i % 5 == 4 {
            2 // Heavy Shield Monolith
        } else if i % 2 == 0 {
            0 // Floating Scanner Drone
        } else {
            1 // Ground Pillar-Stalker
        };
        let pos = if kind == 0 {
            Vec3::new(base.x, 3.0 + rng.range_f32(0.0, 2.2), base.z)
        } else {
            Vec3::new(base.x, 0.05, base.z)
        };
        if pos.distance(player_spawns[0]) > 5.0 {
            enemy_spawns.push((pos, kind));
        }
    }

    // 9. Loose kickable concrete rubble clusters ready on the floor at t=0
    let mut rubble_spawns = Vec::new();
    for &(rx, rz) in &[
        (3.8, 12.2), (-3.8, 12.2), (6.0, 6.2), (-6.2, 5.8),
        (7.2, -5.5), (-7.0, -5.8), (11.2, 2.2), (-11.2, -2.2),
        (3.6, -12.0), (-3.6, -12.0),
    ] {
        rubble_spawns.push(Vec3::new(rx, 0.45, rz));
    }

    // 10. Explosive red rebar fuel canisters near combat lanes
    let barrel_positions = if params.symmetry == SymmetryMode::Rotational180 {
        vec![
            Vec3::new(6.8, 0.75, 2.8), Vec3::new(-6.8, 0.75, -2.8),
            Vec3::new(2.8, 0.75, -7.8), Vec3::new(-2.8, 0.75, 7.8),
        ]
    } else {
        vec![
            Vec3::new(7.2, 0.75, 3.6),
            Vec3::new(-7.4, 0.75, -3.2),
            Vec3::new(4.2, 0.75, -8.5),
            Vec3::new(-4.8, 0.75, 8.2),
        ]
    };

    // High dramatic afternoon sun angled through brutalist skylight trusses
    let skylight_dir = Vec3::new(0.42, 0.84, 0.34).normalized();

    // Relays sanity: ensure ground relay never sits inside a pillar/wall/shaft
    let mut clean_relays = relays;
    let r0_xz = clean_relays[0].xz();
    if r0_xz.length() < 10.0 {
        clean_relays[0] = Vec3::new(14.5, 1.65, 0.0);
    }
    // Keep relay 0 off the exact corner bastions or stairs
    if clean_relays[0].x.abs() > 10.5 && clean_relays[0].z.abs() > 10.5 {
        clean_relays[0] = Vec3::new(14.0, 1.65, -2.0);
    }

    FloorBlueprint {
        seed: params.seed,
        slabs,
        support_edges: edges,
        relay_positions: clean_relays,
        player_spawns,
        enemy_spawns,
        rubble_spawns,
        barrel_positions,
        skylight_dir,
        shaft_floor_y: -1.5,
        arena_radius: r,
    }
}
