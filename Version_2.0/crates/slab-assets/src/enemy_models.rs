use std::f32::consts::{PI, TAU};
use slab_math::{Quat, Vec3};

/// Rich per-vertex PBR + HDR emissive vertex for sculpted multi-material 3D character models.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct RichVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub ao: f32,
    pub color: [f32; 3],
    pub emissive: [f32; 3],
    pub metallic: f32,
}

#[derive(Clone, Debug)]
pub struct RichMeshData {
    pub vertices: Vec<RichVertex>,
    pub indices: Vec<u32>,
}

/// Material descriptor used when sculpting multi-material procedural meshes.
#[derive(Copy, Clone, Debug)]
pub struct MatSpec {
    pub color: Vec3,
    pub emissive: Vec3,
    pub metallic: f32,
}

impl MatSpec {
    pub const fn new(color: Vec3, metallic: f32) -> Self {
        Self { color, emissive: Vec3::ZERO, metallic }
    }
    pub const fn glow(color: Vec3, emissive: Vec3, metallic: f32) -> Self {
        Self { color, emissive, metallic }
    }
}

/// Articulated 9-part sub-meshes for Enemy 1 (Quad-Cannon Armored Reptilian Brute).
/// Coordinate system: stands on `y = 0.0`, facing `-Z`, character RIGHT = `+X`, LEFT = `-X`.
/// Every part is built in its own local pivot space so hierarchical animations connect with zero gaps.
#[derive(Clone, Debug)]
pub struct BruteRigMeshes {
    /// Pivot at (0.0, 0.88, 0.0): heavy armored pelvis, codpiece, hip axles & hip skirts
    pub pelvis: RichMeshData,
    /// Pivot at (0.0, 1.00, 0.0): ribbed belly, broad teal chest cuirass, blazing diamond orange core, dorsal pack, collar gorget & massive domed spiked pauldrons
    pub torso: RichMeshData,
    /// Pivot at (0.0, 1.72, -0.08): organic spiked olive reptilian head, bulldog jaw, angry V-brow horns, glowing predator eyes (tracks player & snarls independently)
    pub head: RichMeshData,
    /// Pivot at right shoulder (0.56, 1.44, -0.02): bicep + integrated quad-cannon receiver + glowing flanks
    pub right_arm_cannon: RichMeshData,
    /// Pivot at left shoulder (-0.62, 1.44, -0.02): heavy clawed left arm
    pub left_arm: RichMeshData,
    /// Pivot at left hip (-0.28, 0.84, 0.0): armored thigh down to knee at (-0.03, -0.40, -0.02)
    pub left_thigh: RichMeshData,
    /// Pivot at left knee (0.0, 0.0, 0.0) (mounted at knee offset (-0.03, -0.40, -0.02) below hip): hexagonal knee guard + flared shin greave + ankle light + 3-clawed armored boot (sole at y = -0.44 so 0.84 - 0.40 - 0.44 = 0.00!)
    pub left_shin_boot: RichMeshData,
    /// Mirror right thigh at (+0.28, 0.84, 0.0), knee at (+0.03, -0.40, -0.02)
    pub right_thigh: RichMeshData,
    /// Mirror right shin/boot at right knee offset (+0.03, -0.40, -0.02) below hip (sole at y = -0.44)
    pub right_shin_boot: RichMeshData,
}

/// Articulated 8-part sub-meshes for Enemy 2 (Gilded-Obsidian Seraphic Winged Drone).
/// Coordinate system: centered around (0, 0, 0), facing `-Z`, right wing = `+X`.
#[derive(Clone, Debug)]
pub struct SeraphRigMeshes {
    /// Pivot at (0.0, 0.26, 0.0): gilded needle-crested spindle helmet + glowing vertical crimson eye slit (tracks player independently)
    pub head: RichMeshData,
    /// Pivot at (0.0, 0.0, 0.0): obsidian teardrop torso, glowing crimson cruciform chest sigil, gold collar spikes & twin gold-trimmed flank shields
    pub torso: RichMeshData,
    /// Pivot at (0.0, -0.54, 0.0): floating ruby orb joint + gold collar + upper tail vane
    pub tail_upper: RichMeshData,
    /// Pivot at (0.0, -0.26, 0.02) relative to tail_upper: lower gold-edged whip tail blade (trails with secondary wave)
    pub tail_lower: RichMeshData,
    /// Pivot at (-0.36, -0.02, 0.02)
    pub left_wing_inner: RichMeshData,
    /// Pivot at (+0.36, -0.02, 0.02)
    pub right_wing_inner: RichMeshData,
    /// Pivot at (-1.04, +0.16, +0.05)
    pub left_wing_outer: RichMeshData,
    /// Pivot at (+1.04, +0.16, +0.05)
    pub right_wing_outer: RichMeshData,
}

impl RichMeshData {
    pub fn new() -> Self {
        Self { vertices: Vec::new(), indices: Vec::new() }
    }

    /// Push a single flat-shaded triangle whose winding is automatically verified to point along `out_hint`.
    pub fn push_tri_out(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        out_hint: Vec3,
        ao0: f32,
        ao1: f32,
        ao2: f32,
        mat: MatSpec,
    ) {
        let mut n = (p1 - p0).cross(p2 - p0);
        let len = n.length();
        if len < 1e-7 {
            return;
        }
        let flip = n.dot(out_hint) < 0.0;
        n = if flip { -n * (1.0 / len) } else { n * (1.0 / len) };
        let base = self.vertices.len() as u32;
        let (a, b, c, aa, ab, ac) = if flip {
            (p0, p2, p1, ao0, ao2, ao1)
        } else {
            (p0, p1, p2, ao0, ao1, ao2)
        };
        let na = n.to_array();
        let col = mat.color.to_array();
        let em = mat.emissive.to_array();
        self.vertices.push(RichVertex { pos: a.to_array(), normal: na, ao: aa, color: col, emissive: em, metallic: mat.metallic });
        self.vertices.push(RichVertex { pos: b.to_array(), normal: na, ao: ab, color: col, emissive: em, metallic: mat.metallic });
        self.vertices.push(RichVertex { pos: c.to_array(), normal: na, ao: ac, color: col, emissive: em, metallic: mat.metallic });
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// Push a flat-shaded quad `(p0, p1, p2, p3)` in perimeter order, oriented outward along `out_hint`.
    pub fn push_quad_out(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        p3: Vec3,
        out_hint: Vec3,
        ao_b: f32,
        ao_t: f32,
        mat: MatSpec,
    ) {
        self.push_tri_out(p0, p1, p2, out_hint, ao_b, ao_b, ao_t, mat);
        self.push_tri_out(p0, p2, p3, out_hint, ao_b, ao_t, ao_t, mat);
    }

    /// Oriented box with per-vertex AO gradient and custom material.
    pub fn push_box_rot(
        &mut self,
        center: Vec3,
        half: Vec3,
        rot: Quat,
        ao_bottom: f32,
        ao_top: f32,
        mat: MatSpec,
    ) {
        let faces: [(Vec3, Vec3, Vec3, f32, f32); 6] = [
            (Vec3::X, Vec3::Y, -Vec3::Z, ao_bottom, ao_top),
            (-Vec3::X, Vec3::Y, Vec3::Z, ao_bottom, ao_top),
            (Vec3::Y, -Vec3::Z, Vec3::X, ao_top, ao_top),
            (-Vec3::Y, Vec3::Z, Vec3::X, ao_bottom, ao_bottom),
            (Vec3::Z, Vec3::Y, Vec3::X, ao_bottom, ao_top),
            (-Vec3::Z, Vec3::Y, -Vec3::X, ao_bottom, ao_top),
        ];
        for (n_l, up_l, right_l, a0, a1) in faces {
            let fc = center + rot.rotate(n_l.mul_vec(half));
            let r = rot.rotate(right_l.mul_vec(half));
            let u = rot.rotate(up_l.mul_vec(half));
            let n = rot.rotate(n_l).normalized();
            let v0 = fc - r - u;
            let v1 = fc + r - u;
            let v2 = fc + r + u;
            let v3 = fc - r + u;
            let base = self.vertices.len() as u32;
            let na = n.to_array();
            let col = mat.color.to_array();
            let em = mat.emissive.to_array();
            self.vertices.push(RichVertex { pos: v0.to_array(), normal: na, ao: a0, color: col, emissive: em, metallic: mat.metallic });
            self.vertices.push(RichVertex { pos: v1.to_array(), normal: na, ao: a0, color: col, emissive: em, metallic: mat.metallic });
            self.vertices.push(RichVertex { pos: v2.to_array(), normal: na, ao: a1, color: col, emissive: em, metallic: mat.metallic });
            self.vertices.push(RichVertex { pos: v3.to_array(), normal: na, ao: a1, color: col, emissive: em, metallic: mat.metallic });
            self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    /// Beveled armor plate (chamfered slab) that catches dramatic directional specular highlights.
    pub fn push_beveled_plate(
        &mut self,
        center: Vec3,
        half: Vec3,
        rot: Quat,
        chamfer: f32,
        mat: MatSpec,
    ) {
        let c = chamfer.min(half.x * 0.35).min(half.y * 0.35).min(half.z * 0.35).max(0.002);
        let hx = half.x - c;
        let hy = half.y - c;
        let hz = half.z - c;
        // Core + 3 crossed chamfer boxes gives crisp faceted armor edges without gaps
        self.push_box_rot(center, Vec3::new(hx, half.y, hz), rot, 0.72, 1.0, mat);
        self.push_box_rot(center, Vec3::new(half.x, hy, hz), rot, 0.68, 0.96, mat);
        self.push_box_rot(center, Vec3::new(hx, hy, half.z), rot, 0.68, 0.96, mat);
    }

    /// Tapered frustum / cylinder / octagonal armor limb between `p0` and `p1`.
    pub fn push_frustum(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        r0: Vec3, // (rx, rz) used in local basis perpendicular to axis; only x and y fields used
        r1: Vec3,
        segs: u32,
        cap0: bool,
        cap1: bool,
        mat: MatSpec,
    ) {
        let axis_v = p1 - p0;
        let len = axis_v.length();
        if len < 1e-5 || segs < 3 {
            return;
        }
        let a = axis_v * (1.0 / len);
        let ref_v = if a.y.abs() < 0.92 { Vec3::Y } else { Vec3::X };
        let t = a.cross(ref_v).normalized();
        let b = a.cross(t).normalized();

        let mut ring0 = Vec::with_capacity(segs as usize);
        let mut ring1 = Vec::with_capacity(segs as usize);
        let mut dirs = Vec::with_capacity(segs as usize);
        for i in 0..segs {
            let ang = (i as f32 / segs as f32) * TAU + PI / segs as f32;
            let (s, c) = ang.sin_cos();
            let d = t * c + b * s;
            dirs.push(d);
            ring0.push(p0 + t * (c * r0.x) + b * (s * r0.y));
            ring1.push(p1 + t * (c * r1.x) + b * (s * r1.y));
        }

        for i in 0..segs as usize {
            let j = (i + 1) % segs as usize;
            let mid_dir = (dirs[i] + dirs[j]).normalized();
            self.push_quad_out(ring0[i], ring0[j], ring1[j], ring1[i], mid_dir, 0.72, 1.0, mat);
        }
        if cap0 && (r0.x > 1e-4 && r0.y > 1e-4) {
            for i in 0..segs as usize {
                let j = (i + 1) % segs as usize;
                self.push_tri_out(p0, ring0[j], ring0[i], -a, 0.70, 0.74, 0.74, mat);
            }
        }
        if cap1 && (r1.x > 1e-4 && r1.y > 1e-4) {
            for i in 0..segs as usize {
                let j = (i + 1) % segs as usize;
                self.push_tri_out(p1, ring1[i], ring1[j], a, 0.96, 0.92, 0.92, mat);
            }
        }
    }

    /// Conical spike or horn from `base` (radius `r`) to sharp `tip`.
    pub fn push_cone(&mut self, base: Vec3, tip: Vec3, radius: f32, segs: u32, mat: MatSpec) {
        let axis_v = tip - base;
        let len = axis_v.length();
        if len < 1e-5 || segs < 3 {
            return;
        }
        let a = axis_v * (1.0 / len);
        let ref_v = if a.y.abs() < 0.92 { Vec3::Y } else { Vec3::X };
        let t = a.cross(ref_v).normalized();
        let b = a.cross(t).normalized();
        let mut ring = Vec::with_capacity(segs as usize);
        let mut dirs = Vec::with_capacity(segs as usize);
        for i in 0..segs {
            let ang = (i as f32 / segs as f32) * TAU;
            let (s, c) = ang.sin_cos();
            let d = t * c + b * s;
            dirs.push(d);
            ring.push(base + d * radius);
        }
        for i in 0..segs as usize {
            let j = (i + 1) % segs as usize;
            let out = (dirs[i] + dirs[j]).normalized() + a * 0.25;
            self.push_tri_out(ring[i], ring[j], tip, out, 0.72, 0.72, 1.0, mat);
            self.push_tri_out(base, ring[j], ring[i], -a, 0.65, 0.72, 0.72, mat);
        }
    }

    /// Faceted or smooth ellipsoid dome/gem (`lat_min_frac..=lat_max_frac` in `-1.0..=1.0` allows domes!).
    pub fn push_ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        rot: Quat,
        lat_segs: u32,
        lon_segs: u32,
        lat_min_frac: f32,
        lat_max_frac: f32,
        mat: MatSpec,
    ) {
        let min_phi = (lat_min_frac.clamp(-1.0, 1.0)) * (PI * 0.5);
        let max_phi = (lat_max_frac.clamp(-1.0, 1.0)) * (PI * 0.5);
        let pt = |phi: f32, theta: f32| -> (Vec3, Vec3) {
            let cp = phi.cos();
            let sp = phi.sin();
            let ct = theta.cos();
            let st = theta.sin();
            let local = Vec3::new(cp * ct * radii.x, sp * radii.y, cp * st * radii.z);
            let n_l = Vec3::new(cp * ct / radii.x.max(1e-4), sp / radii.y.max(1e-4), cp * st / radii.z.max(1e-4)).normalized();
            (center + rot.rotate(local), rot.rotate(n_l).normalized())
        };

        for la in 0..lat_segs {
            let f0 = la as f32 / lat_segs as f32;
            let f1 = (la + 1) as f32 / lat_segs as f32;
            let phi0 = min_phi + (max_phi - min_phi) * f0;
            let phi1 = min_phi + (max_phi - min_phi) * f1;
            let ao0 = 0.62 + 0.38 * (phi0.sin() * 0.5 + 0.5);
            let ao1 = 0.62 + 0.38 * (phi1.sin() * 0.5 + 0.5);
            for lo in 0..lon_segs {
                let th0 = (lo as f32 / lon_segs as f32) * TAU;
                let th1 = ((lo + 1) as f32 / lon_segs as f32) * TAU;
                let (p00, n00) = pt(phi0, th0);
                let (p01, n01) = pt(phi0, th1);
                let (p11, n11) = pt(phi1, th1);
                let (p10, n10) = pt(phi1, th0);
                let hint = (n00 + n01 + n11 + n10).normalized();
                if p00.distance_sq(p01) > 1e-8 && p10.distance_sq(p11) > 1e-8 {
                    self.push_quad_out(p00, p01, p11, p10, hint, ao0, ao1, mat);
                } else if p10.distance_sq(p11) <= 1e-8 {
                    self.push_tri_out(p00, p01, p10, hint, ao0, ao0, ao1, mat);
                } else {
                    self.push_tri_out(p00, p11, p10, hint, ao0, ao1, ao1, mat);
                }
            }
        }
    }

    /// Faceted diamond/bipyramid gem (chest reactor core, ruby crystals, eye visor).
    pub fn push_diamond(&mut self, center: Vec3, half: Vec3, rot: Quat, mat: MatSpec) {
        let top = center + rot.rotate(Vec3::new(0.0, half.y, 0.0));
        let bot = center + rot.rotate(Vec3::new(0.0, -half.y, 0.0));
        let ring = [
            center + rot.rotate(Vec3::new(half.x, 0.0, 0.0)),
            center + rot.rotate(Vec3::new(0.0, 0.0, -half.z)),
            center + rot.rotate(Vec3::new(-half.x, 0.0, 0.0)),
            center + rot.rotate(Vec3::new(0.0, 0.0, half.z)),
        ];
        for i in 0..4 {
            let p0 = ring[i];
            let p1 = ring[(i + 1) % 4];
            let out_u = ((p0 + p1 + top) * (1.0 / 3.0) - center).normalized();
            self.push_tri_out(top, p0, p1, out_u, 1.0, 0.88, 0.88, mat);
            let out_b = ((p0 + p1 + bot) * (1.0 / 3.0) - center).normalized();
            self.push_tri_out(bot, p1, p0, out_b, 0.72, 0.85, 0.85, mat);
        }
    }

    /// Swept, faceted curved airfoil/feather blade along a 3D spine of `(pos, chord_dir, half_chord, half_thick)`.
    /// Ideal for Seraphic wing feathers, curved obsidian vanes, and gold-edged shields!
    pub fn push_curved_blade(
        &mut self,
        stations: &[(Vec3, Vec3, f32, f32)],
        mat_body: MatSpec,
        mat_seam: Option<MatSpec>,
    ) {
        if stations.len() < 2 {
            return;
        }
        // Build 4-point diamond/airfoil cross-section rings at each station:
        // [leading_edge, front_ridge, trailing_edge, back_ridge]
        let mut rings: Vec<[Vec3; 4]> = Vec::with_capacity(stations.len());
        for i in 0..stations.len() {
            let (p, chord_raw, hc, ht) = stations[i];
            let tang = if i == 0 {
                (stations[1].0 - p).normalized()
            } else if i + 1 == stations.len() {
                (p - stations[i - 1].0).normalized()
            } else {
                (stations[i + 1].0 - stations[i - 1].0).normalized()
            };
            // Orthonormalize chord perpendicular to tangent
            let chord = (chord_raw - tang * chord_raw.dot(tang)).normalize_or(Vec3::Y);
            let normal = tang.cross(chord).normalize_or(Vec3::Z);
            rings.push([
                p + chord * hc,
                p + normal * ht,
                p - chord * hc,
                p - normal * ht,
            ]);
        }

        for i in 0..rings.len() - 1 {
            let r0 = rings[i];
            let r1 = rings[i + 1];
            let mid_c = (stations[i].0 + stations[i + 1].0) * 0.5;
            for k in 0..4 {
                let kn = (k + 1) % 4;
                let face_c = (r0[k] + r0[kn] + r1[kn] + r1[k]) * 0.25;
                let out = (face_c - mid_c).normalize_or(Vec3::Y);
                let ao_b = if k == 0 || k == 3 { 0.96 } else { 0.78 };
                let ao_t = if k == 0 || k == 3 { 1.0 } else { 0.84 };
                self.push_quad_out(r0[k], r0[kn], r1[kn], r1[k], out, ao_b, ao_t, mat_body);
            }
            // Add crisp dark faceted panel-seam rib band at station junction for authentic segmented look
            if let Some(sm) = mat_seam {
                if i > 0 && i + 1 < rings.len() {
                    let p = stations[i].0;
                    let cdir = stations[i].1.normalized();
                    let hc = stations[i].2;
                    let ht = stations[i].3;
                    let tang = (stations[i + 1].0 - stations[i - 1].0).normalized();
                    let norm = tang.cross(cdir).normalize_or(Vec3::Z);
                    // Build thin collar quad loop protruding 0.004m
                    let eps_t = tang * 0.008;
                    let s0 = [
                        p - eps_t + cdir * (hc + 0.004),
                        p - eps_t + norm * (ht + 0.004),
                        p - eps_t - cdir * (hc + 0.004),
                        p - eps_t - norm * (ht + 0.004),
                    ];
                    let s1 = [
                        p + eps_t + cdir * (hc + 0.004),
                        p + eps_t + norm * (ht + 0.004),
                        p + eps_t - cdir * (hc + 0.004),
                        p + eps_t - norm * (ht + 0.004),
                    ];
                    for k in 0..4 {
                        let kn = (k + 1) % 4;
                        let out = ((s0[k] + s0[kn] + s1[kn] + s1[k]) * 0.25 - p).normalize_or(Vec3::Y);
                        self.push_quad_out(s0[k], s0[kn], s1[kn], s1[k], out, 0.75, 0.82, sm);
                    }
                }
            }
        }
        // Cap root & tip cleanly
        let root_c = stations[0].0;
        let root_out = (stations[0].0 - stations[1].0).normalized();
        for k in 0..4 {
            let kn = (k + 1) % 4;
            self.push_tri_out(root_c, rings[0][kn], rings[0][k], root_out, 0.72, 0.8, 0.8, mat_body);
        }
        let last = rings.len() - 1;
        let tip_c = stations[last].0;
        let tip_out = (stations[last].0 - stations[last - 1].0).normalized();
        for k in 0..4 {
            let kn = (k + 1) % 4;
            self.push_tri_out(tip_c, rings[last][k], rings[last][kn], tip_out, 1.0, 0.9, 0.9, mat_body);
        }
    }
}

// =========================================================================
// ENEMY 1: ARMORED REPTILIAN BRUTE JUGGERNAUT (Reference Image 1)
// Heavy teal power-armor, spiked olive reptilian head, blazing diamond orange
// chest reactor, spiked dorsal-fin pauldrons, 4-barrel orange arm cannon,
// 3-clawed stompy armored boots.
// Coordinate system: stands on y=0, facing -Z, character RIGHT = +X.
// =========================================================================

pub fn gen_brute_enemy_rig() -> BruteRigMeshes {
    // True sRGB->Linear calibrated PBR palette matching Reference Image 1 under ACES Filmic!
    // Deep ocean-teal power armor (#235B6E -> linear ~0.015, 0.105, 0.155)
    let teal_mid = MatSpec::new(Vec3::new(0.018, 0.115, 0.168), 0.80);
    let teal_hi = MatSpec::new(Vec3::new(0.042, 0.195, 0.255), 0.82);
    let teal_dark = MatSpec::new(Vec3::new(0.009, 0.048, 0.072), 0.76);
    let gunmetal = MatSpec::new(Vec3::new(0.022, 0.026, 0.032), 0.88);
    let claw_dark = MatSpec::new(Vec3::new(0.032, 0.036, 0.040), 0.86);

    // Organic olive-green reptilian skin (#828A3C crown, #4C5620 jaw -> linear)
    let skin_crown = MatSpec::new(Vec3::new(0.185, 0.205, 0.042), 0.06);
    let skin_jaw = MatSpec::new(Vec3::new(0.092, 0.118, 0.022), 0.07);
    let skin_brow = MatSpec::new(Vec3::new(0.245, 0.240, 0.056), 0.06);
    let skin_dark = MatSpec::new(Vec3::new(0.024, 0.032, 0.008), 0.08);
    let head_spike = MatSpec::new(Vec3::new(0.185, 0.062, 0.014), 0.14);
    let belly_scale = MatSpec::new(Vec3::new(0.052, 0.070, 0.024), 0.20);

    // Vivid incandescent amber-orange energy reactor & quad-barrel plasma bores
    let core_blaze = MatSpec::glow(Vec3::new(1.0, 0.42, 0.04), Vec3::new(3.6, 1.15, 0.08), 0.20);
    let core_hot = MatSpec::glow(Vec3::new(1.0, 0.78, 0.30), Vec3::new(4.8, 2.30, 0.35), 0.15);
    let amber_glow = MatSpec::glow(Vec3::new(0.95, 0.34, 0.02), Vec3::new(2.2, 0.62, 0.04), 0.30);
    let muzzle_glow = MatSpec::glow(Vec3::new(1.0, 0.38, 0.03), Vec3::new(3.4, 1.05, 0.07), 0.22);
    let eye_glow = MatSpec::glow(Vec3::new(1.0, 0.45, 0.04), Vec3::new(2.8, 0.85, 0.06), 0.10);

    // ---------------------------------------------------------------------
    // 1. PELVIS — Pivot at (0.0, 0.88, 0.0)
    // Heavy armored pelvis, codpiece, hip axles, hip skirts & waist ball socket
    // ---------------------------------------------------------------------
    let mut pelvis = RichMeshData::new();
    // Heavy armored pelvis & codpiece (world y = 0.76..1.00 -> local y = -0.12..+0.12)
    pelvis.push_beveled_plate(Vec3::new(0.0, 0.01, 0.0), Vec3::new(0.32, 0.12, 0.24), Quat::IDENTITY, 0.03, teal_dark);
    pelvis.push_beveled_plate(Vec3::new(0.0, -0.01, -0.22), Vec3::new(0.15, 0.14, 0.08), Quat::from_euler_yxz(0.0, 0.18, 0.0), 0.025, teal_mid);
    // Glowing amber codpiece belt trapezoid
    pelvis.push_box_rot(Vec3::new(0.0, 0.06, -0.295), Vec3::new(0.055, 0.038, 0.018), Quat::IDENTITY, 0.9, 1.0, amber_glow);
    // Waist articulation gimbal ball (world y = 0.94..1.06 -> local y = +0.06..+0.18) prevents seam gaps during torso bend/twist
    pelvis.push_ellipsoid(Vec3::new(0.0, 0.11, 0.01), Vec3::new(0.24, 0.08, 0.19), Quat::IDENTITY, 4, 8, -0.5, 1.0, gunmetal);
    // Side hip armor skirts & mechanical hip axles (world y = 0.84 -> local y = -0.04)
    for sx in [-1.0f32, 1.0] {
        pelvis.push_frustum(
            Vec3::new(sx * 0.18, -0.04, 0.0),
            Vec3::new(sx * 0.36, -0.04, 0.0),
            Vec3::new(0.11, 0.11, 0.0),
            Vec3::new(0.10, 0.10, 0.0),
            8, true, true, gunmetal,
        );
        pelvis.push_beveled_plate(
            Vec3::new(sx * 0.36, 0.06, -0.02),
            Vec3::new(0.075, 0.13, 0.21),
            Quat::from_euler_yxz(0.0, 0.0, sx * -0.18),
            0.02,
            teal_mid,
        );
    }

    // ---------------------------------------------------------------------
    // 2. TORSO & MASSIVE LAYERED PAULDRONS — Pivot at (0.0, 1.00, 0.0)
    // All world Y coordinates offset by -1.00 so bind pose aligns identically.
    // ---------------------------------------------------------------------
    let mut torso = RichMeshData::new();

    // Ribbed scaly olive abdomen + armored waist obliques (world y = 0.98..1.24 -> local -0.02..+0.24)
    torso.push_frustum(
        Vec3::new(0.0, -0.02, 0.02),
        Vec3::new(0.0, 0.24, 0.0),
        Vec3::new(0.28, 0.22, 0.0),
        Vec3::new(0.37, 0.28, 0.0),
        8, true, false, gunmetal,
    );
    for r in 0..4 {
        let ry = 0.01 + r as f32 * 0.055;
        let rw = 0.16 + (r as f32 * 0.018);
        torso.push_box_rot(Vec3::new(0.0, ry, -0.235), Vec3::new(rw, 0.020, 0.05), Quat::IDENTITY, 0.65, 0.95, belly_scale);
        // Sculpted scale dimples across belly
        for k in [-1, 0, 1] {
            torso.push_box_rot(
                Vec3::new(k as f32 * 0.075, ry, -0.275),
                Vec3::new(0.028, 0.016, 0.02),
                Quat::IDENTITY, 0.72, 0.95, belly_scale,
            );
        }
    }
    for sx in [-1.0f32, 1.0] {
        torso.push_beveled_plate(
            Vec3::new(sx * 0.28, 0.11, -0.14),
            Vec3::new(0.11, 0.11, 0.14),
            Quat::from_euler_yxz(sx * -0.35, 0.0, sx * 0.12),
            0.02,
            teal_mid,
        );
    }

    // Massive broad chest cuirass (world y = 1.18..1.68 -> local +0.18..+0.68)
    torso.push_beveled_plate(Vec3::new(0.0, 0.43, 0.02), Vec3::new(0.45, 0.25, 0.29), Quat::IDENTITY, 0.05, teal_dark);
    // Sculpted left & right upper pectoral armor domes framing the chest reactor
    for sx in [-1.0f32, 1.0] {
        torso.push_beveled_plate(
            Vec3::new(sx * 0.22, 0.49, -0.21),
            Vec3::new(0.21, 0.17, 0.13),
            Quat::from_euler_yxz(sx * -0.24, -0.10, sx * -0.10),
            0.032,
            teal_mid,
        );
        torso.push_beveled_plate(
            Vec3::new(sx * 0.24, 0.54, -0.25),
            Vec3::new(0.15, 0.09, 0.08),
            Quat::from_euler_yxz(sx * -0.28, -0.15, sx * -0.16),
            0.022,
            teal_hi,
        );
        // Glowing orange energy conduits branching from chest core to shoulders
        torso.push_box_rot(
            Vec3::new(sx * 0.17, 0.53, -0.32),
            Vec3::new(0.11, 0.016, 0.018),
            Quat::from_euler_yxz(sx * -0.24, 0.0, sx * 0.42),
            0.9, 1.0, amber_glow,
        );
        // Lower pectoral amber vent slits
        torso.push_box_rot(
            Vec3::new(sx * 0.25, 0.33, -0.305),
            Vec3::new(0.068, 0.020, 0.020),
            Quat::from_euler_yxz(sx * -0.24, 0.0, sx * -0.15),
            0.9, 1.0, amber_glow,
        );
    }
    // Lower sternum V-shield under reactor core
    torso.push_beveled_plate(
        Vec3::new(0.0, 0.25, -0.26),
        Vec3::new(0.17, 0.09, 0.09),
        Quat::from_euler_yxz(0.0, 0.16, 0.0),
        0.025,
        teal_mid,
    );

    // BLAZING DIAMOND ORANGE CHEST REACTOR CORE (signature centerpiece of Image 1!)
    torso.push_diamond(Vec3::new(0.0, 0.44, -0.30), Vec3::new(0.125, 0.145, 0.055), Quat::IDENTITY, gunmetal);
    torso.push_diamond(Vec3::new(0.0, 0.44, -0.335), Vec3::new(0.092, 0.115, 0.042), Quat::IDENTITY, core_blaze);
    torso.push_diamond(Vec3::new(0.0, 0.44, -0.358), Vec3::new(0.046, 0.062, 0.024), Quat::IDENTITY, core_hot);

    // Armored dorsal power-pack on back (so back views look badass too)
    torso.push_beveled_plate(Vec3::new(0.0, 0.44, 0.34), Vec3::new(0.32, 0.24, 0.14), Quat::IDENTITY, 0.035, teal_mid);
    for sx in [-1.0f32, 1.0] {
        torso.push_frustum(
            Vec3::new(sx * 0.19, 0.22, 0.38),
            Vec3::new(sx * 0.22, 0.68, 0.36),
            Vec3::new(0.085, 0.085, 0.0),
            Vec3::new(0.10, 0.10, 0.0),
            8, true, true, gunmetal,
        );
        torso.push_box_rot(Vec3::new(sx * 0.19, 0.44, 0.48), Vec3::new(0.035, 0.10, 0.015), Quat::IDENTITY, 0.9, 1.0, amber_glow);
    }

    // Thick armored collar gorget & recessed dark neck socket framing the reptilian head
    torso.push_frustum(
        Vec3::new(0.0, 0.60, -0.05),
        Vec3::new(0.0, 0.72, -0.07),
        Vec3::new(0.165, 0.165, 0.0),
        Vec3::new(0.135, 0.135, 0.0),
        8, true, true, gunmetal,
    );
    for i in 0..7 {
        let ang = -0.35 * PI + (i as f32 / 6.0) * (1.70 * PI);
        let cx = ang.cos() * 0.28;
        let cz = ang.sin() * 0.24 + 0.02;
        let yaw_seg = -ang + PI * 0.5;
        torso.push_beveled_plate(
            Vec3::new(cx, 0.67, cz),
            Vec3::new(0.095, 0.065, 0.065),
            Quat::from_euler_yxz(yaw_seg, 0.15, 0.0),
            0.018,
            teal_hi,
        );
    }
    // Front gorget amber lights
    for sx in [-1.0f32, 1.0] {
        torso.push_box_rot(Vec3::new(sx * 0.16, 0.65, -0.26), Vec3::new(0.045, 0.016, 0.02), Quat::from_euler_yxz(sx * -0.45, 0.0, 0.0), 0.9, 1.0, amber_glow);
    }

    // --- MASSIVE LAYERED DOMED PAULDRONS WITH DORSAL FINS & AMBER ORB SOCKETS ---
    for sx in [-1.0f32, 1.0] {
        let pc = Vec3::new(sx * 0.58, 0.56, -0.01);
        let prot = Quat::from_euler_yxz(0.0, 0.0, sx * -0.26);
        // Inner dark shoulder joint core
        torso.push_ellipsoid(pc + Vec3::new(0.0, -0.05, 0.0), Vec3::new(0.22, 0.19, 0.24), prot, 5, 10, -1.0, 1.0, gunmetal);
        // Massive upper domed teal pauldron shell
        torso.push_ellipsoid(pc + Vec3::new(sx * 0.03, 0.04, 0.0), Vec3::new(0.29, 0.24, 0.30), prot, 6, 12, -0.20, 1.0, teal_mid);
        // Layered outer scalloped rim plate
        torso.push_beveled_plate(
            pc + Vec3::new(sx * 0.14, -0.05, 0.0),
            Vec3::new(0.16, 0.09, 0.27),
            Quat::from_euler_yxz(0.0, 0.0, sx * -0.42),
            0.024,
            teal_hi,
        );
        // Iconic tall upright dorsal stabilizer blade fin behind neck!
        torso.push_beveled_plate(
            Vec3::new(sx * 0.42, 0.88, 0.04),
            Vec3::new(0.038, 0.175, 0.085),
            Quat::from_euler_yxz(sx * 0.15, -0.14, sx * -0.24),
            0.012,
            teal_hi,
        );
        // Circular recessed glowing orange sensor/thruster orb on front-outer pauldron!
        let orb_pos = pc + Vec3::new(sx * 0.09, 0.04, -0.255);
        let orb_axis = Vec3::new(sx * 0.28, 0.14, -0.95).normalized();
        torso.push_frustum(
            orb_pos - orb_axis * 0.03,
            orb_pos + orb_axis * 0.025,
            Vec3::new(0.072, 0.072, 0.0),
            Vec3::new(0.068, 0.068, 0.0),
            8, true, true, gunmetal,
        );
        torso.push_ellipsoid(orb_pos + orb_axis * 0.022, Vec3::splat(0.048), Quat::IDENTITY, 4, 8, -1.0, 1.0, amber_glow);
        // 3 aggressive conical armor spikes jutting out along pauldron ridge
        for sp_i in 0..3 {
            let f = sp_i as f32;
            let sb = pc + Vec3::new(sx * (0.14 + f * 0.045), 0.22 - f * 0.045, -0.04 + f * 0.06);
            let sd = Vec3::new(sx * (0.55 + f * 0.12), 0.80 - f * 0.12, -0.05 + f * 0.1).normalized();
            torso.push_cone(sb, sb + sd * (0.11 - f * 0.015), 0.030 - f * 0.004, 5, claw_dark);
        }
    }

    // ---------------------------------------------------------------------
    // 3. ORGANIC SPIKED REPTILIAN HEAD — Pivot at (0.0, 1.72, -0.08)
    // Mounted at (0.0, +0.72, -0.08) relative to torso pivot (0.0, 1.00, 0.0).
    // ---------------------------------------------------------------------
    let mut head = RichMeshData::new();
    // Sturdy organic neck stem seated inside the torso gorget socket so head can pitch/yaw with zero gap
    head.push_frustum(
        Vec3::new(0.0, -0.06, 0.01),
        Vec3::new(0.0, 0.05, -0.01),
        Vec3::new(0.125, 0.125, 0.0),
        Vec3::new(0.145, 0.145, 0.0),
        8, true, true, skin_jaw,
    );
    // Original world head center was (0.0, 1.79, -0.10) -> local (0.0, +0.07, -0.02)
    let hc = Vec3::new(0.0, 0.07, -0.02);
    // Broad domed olive cranium (slightly wider & squatter like Image 1!)
    head.push_ellipsoid(hc + Vec3::new(0.0, 0.035, 0.0), Vec3::new(0.225, 0.190, 0.220), Quat::IDENTITY, 7, 12, -0.25, 1.0, skin_crown);
    // Heavy broad reptilian jaw & wide bulldog cheeks
    head.push_ellipsoid(hc + Vec3::new(0.0, -0.072, -0.02), Vec3::new(0.235, 0.125, 0.215), Quat::IDENTITY, 5, 12, -1.0, 0.35, skin_jaw);
    // Wide pug/bulldog protruding muzzle bridge & thick frowning upper lip
    head.push_ellipsoid(hc + Vec3::new(0.0, -0.062, -0.185), Vec3::new(0.170, 0.066, 0.088), Quat::IDENTITY, 4, 10, -1.0, 1.0, skin_jaw);
    // Deep downturned frowning mouth cleft (wide menacing bulldog frown!)
    head.push_box_rot(hc + Vec3::new(0.0, -0.095, -0.255), Vec3::new(0.128, 0.020, 0.038), Quat::IDENTITY, 0.2, 0.3, skin_dark);
    for sx in [-1.0f32, 1.0] {
        head.push_box_rot(
            hc + Vec3::new(sx * 0.128, -0.115, -0.232),
            Vec3::new(0.042, 0.018, 0.038),
            Quat::from_euler_yxz(sx * -0.35, 0.0, sx * -0.58),
            0.2, 0.3, skin_dark,
        );
    }
    // Heavy flat lower jaw chin
    head.push_ellipsoid(hc + Vec3::new(0.0, -0.135, -0.155), Vec3::new(0.160, 0.056, 0.098), Quat::IDENTITY, 4, 10, -1.0, 1.0, skin_jaw);

    // Prominent V-angled flared angry brow horn ridges (signature expression of Image 1!)
    for sx in [-1.0f32, 1.0] {
        // Thick armored organic brow horn flaring outward & upward
        head.push_cone(
            hc + Vec3::new(sx * 0.038, 0.010, -0.215),
            hc + Vec3::new(sx * 0.255, 0.102, -0.175),
            0.054,
            6,
            skin_brow,
        );
        // Dark deeply recessed eye socket
        head.push_ellipsoid(
            hc + Vec3::new(sx * 0.100, -0.015, -0.215),
            Vec3::new(0.058, 0.040, 0.038),
            Quat::IDENTITY, 3, 6, -1.0, 1.0, skin_dark,
        );
        // Fierce glowing amber predator eye
        head.push_ellipsoid(
            hc + Vec3::new(sx * 0.096, -0.017, -0.244),
            Vec3::new(0.024, 0.015, 0.015),
            Quat::IDENTITY, 3, 6, -1.0, 1.0, eye_glow,
        );
        // Metallic cheek jaw-bolt respirator port
        head.push_frustum(
            hc + Vec3::new(sx * 0.180, -0.085, -0.120),
            hc + Vec3::new(sx * 0.232, -0.090, -0.135),
            Vec3::new(0.030, 0.030, 0.0),
            Vec3::new(0.024, 0.024, 0.0),
            6, true, true, gunmetal,
        );
    }

    // Dark reptilian freckles/nodules across upper forehead
    for &(fx, fy, fz) in &[
        (-0.075f32, 0.125f32, -0.165f32), (0.075, 0.125, -0.165),
        (0.0, 0.145, -0.175), (-0.13, 0.095, -0.14), (0.13, 0.095, -0.14),
        (-0.045, 0.175, -0.12), (0.045, 0.175, -0.12),
    ] {
        head.push_ellipsoid(hc + Vec3::new(fx, fy, fz), Vec3::splat(0.018), Quat::IDENTITY, 3, 5, -1.0, 1.0, skin_dark);
    }

    // Spiked/studded organic reptilian crown nodules (14 spikes + dark spots across dome!)
    let crown_spikes: [(f32, f32, f32, f32); 14] = [
        (0.0, 0.215, -0.02, 0.045),
        (0.0, 0.200, -0.10, 0.038),
        (0.0, 0.200, 0.07, 0.042),
        (-0.085, 0.195, -0.07, 0.038),
        (0.085, 0.195, -0.07, 0.038),
        (-0.095, 0.195, 0.03, 0.040),
        (0.095, 0.195, 0.03, 0.040),
        (-0.155, 0.155, -0.04, 0.036),
        (0.155, 0.155, -0.04, 0.036),
        (-0.150, 0.150, 0.06, 0.038),
        (0.150, 0.150, 0.06, 0.038),
        (-0.055, 0.175, -0.145, 0.028),
        (0.055, 0.175, -0.145, 0.028),
        (0.0, 0.165, 0.14, 0.036),
    ];
    for &(ox, oy, oz, h) in &crown_spikes {
        let base = hc + Vec3::new(ox, oy, oz);
        let dir = Vec3::new(ox, oy + 0.04, oz).normalized();
        head.push_cone(base - dir * 0.012, base + dir * h, 0.019, 5, head_spike);
    }

    // ---------------------------------------------------------------------
    // 2. RIGHT ARM — MASSIVE QUAD-BARREL ROTARY PLASMA ARM CANNON
    // Pivot = right shoulder (+0.57, 1.44, -0.02), tucked heroically close!
    // ---------------------------------------------------------------------
    let mut r_arm = RichMeshData::new();
    // Bulky upper bicep armor
    r_arm.push_frustum(
        Vec3::new(0.02, 0.0, 0.0),
        Vec3::new(0.07, -0.36, -0.04),
        Vec3::new(0.15, 0.16, 0.0),
        Vec3::new(0.14, 0.15, 0.0),
        8, true, true, teal_mid,
    );
    // Heavy outer bicep armor shield + dark elbow piston sphere
    r_arm.push_beveled_plate(Vec3::new(0.13, -0.18, -0.02), Vec3::new(0.075, 0.145, 0.135), Quat::from_euler_yxz(0.0, 0.0, -0.10), 0.02, teal_hi);
    r_arm.push_ellipsoid(Vec3::new(0.08, -0.38, -0.05), Vec3::new(0.13, 0.12, 0.13), Quat::IDENTITY, 4, 8, -1.0, 1.0, gunmetal);

    // Massive integrated forearm cannon housing pointing forward along -Z!
    let c_y = -0.47;
    let c_x = 0.07;
    // Main heavy gunmetal cannon core receiver
    r_arm.push_beveled_plate(Vec3::new(c_x, c_y, -0.38), Vec3::new(0.175, 0.185, 0.34), Quat::IDENTITY, 0.03, gunmetal);
    // Faceted teal dorsal armor shroud covering upper half of cannon
    r_arm.push_beveled_plate(Vec3::new(c_x, c_y + 0.11, -0.34), Vec3::new(0.185, 0.105, 0.30), Quat::IDENTITY, 0.028, teal_mid);
    // Outer flank teal ribbed casing + glowing orange side heat-channels (very prominent in Image 1!)
    for sx in [-1.0f32, 1.0] {
        r_arm.push_beveled_plate(
            Vec3::new(c_x + sx * 0.175, c_y, -0.38),
            Vec3::new(0.040, 0.125, 0.27),
            Quat::IDENTITY, 0.012, teal_hi,
        );
        // Glowing orange heat strip recessed along cannon flanks
        r_arm.push_box_rot(
            Vec3::new(c_x + sx * 0.212, c_y - 0.02, -0.44),
            Vec3::new(0.012, 0.032, 0.19),
            Quat::IDENTITY, 0.9, 1.0, amber_glow,
        );
    }
    // Top dorsal glowing amber status strip + cooling vents
    r_arm.push_box_rot(Vec3::new(c_x, c_y + 0.218, -0.44), Vec3::new(0.036, 0.012, 0.16), Quat::IDENTITY, 0.9, 1.0, amber_glow);
    // Heavy curved claw-hand fingers gripping the inner side of the arm cannon
    for fi in 0..3 {
        let fz = -0.30 - fi as f32 * 0.10;
        r_arm.push_cone(
            Vec3::new(c_x - 0.16, c_y + 0.02, fz),
            Vec3::new(c_x - 0.19, c_y - 0.15, fz - 0.06),
            0.034,
            5,
            claw_dark,
        );
    }

    // 4-BARREL DIAMOND/CROSS ROTARY PLASMA MUZZLE CLUSTER (exact match to Image 1!)
    // Front armored muzzle collar plate
    r_arm.push_frustum(
        Vec3::new(c_x, c_y, -0.68),
        Vec3::new(c_x, c_y, -0.75),
        Vec3::new(0.185, 0.185, 0.0),
        Vec3::new(0.17, 0.17, 0.0),
        8, true, true, gunmetal,
    );
    // 4 barrels arranged in a diamond (top, bottom, outer-right, inner-left)
    let barrel_offsets: [(f32, f32); 4] = [
        (0.0, 0.092),
        (0.0, -0.092),
        (0.092, 0.0),
        (-0.092, 0.0),
    ];
    for &(bx, by) in &barrel_offsets {
        // Thick gunmetal barrel jacket
        r_arm.push_frustum(
            Vec3::new(c_x + bx, c_y + by, -0.72),
            Vec3::new(c_x + bx, c_y + by, -0.96),
            Vec3::new(0.064, 0.064, 0.0),
            Vec3::new(0.058, 0.058, 0.0),
            8, true, true, gunmetal,
        );
        // Blazing incandescent orange plasma bore glowing at the tip of every barrel!
        r_arm.push_ellipsoid(
            Vec3::new(c_x + bx, c_y + by, -0.955),
            Vec3::new(0.044, 0.044, 0.024),
            Quat::IDENTITY, 4, 8, -1.0, 1.0, muzzle_glow,
        );
        r_arm.push_ellipsoid(
            Vec3::new(c_x + bx, c_y + by, -0.972),
            Vec3::new(0.022, 0.022, 0.014),
            Quat::IDENTITY, 3, 6, -1.0, 1.0, core_hot,
        );
    }

    // ---------------------------------------------------------------------
    // 3. LEFT ARM — HEAVY ARMORED GAUNTLET & 3-CLAWED HAND
    // Pivot = left shoulder (-0.62, 1.44, -0.02)
    // ---------------------------------------------------------------------
    let mut l_arm = RichMeshData::new();
    // Organic dark olive/teal shoulder muscle & bulky armored bicep
    l_arm.push_ellipsoid(Vec3::new(-0.05, -0.10, -0.01), Vec3::new(0.145, 0.14, 0.145), Quat::IDENTITY, 4, 8, -1.0, 1.0, belly_scale);
    l_arm.push_frustum(
        Vec3::new(-0.06, -0.06, 0.0),
        Vec3::new(-0.14, -0.36, -0.04),
        Vec3::new(0.14, 0.14, 0.0),
        Vec3::new(0.135, 0.135, 0.0),
        8, true, true, teal_dark,
    );
    l_arm.push_beveled_plate(Vec3::new(-0.17, -0.22, -0.02), Vec3::new(0.08, 0.13, 0.13), Quat::from_euler_yxz(0.0, 0.0, 0.14), 0.02, teal_mid);
    // Heavy elbow joint & flared faceted forearm gauntlet
    l_arm.push_ellipsoid(Vec3::new(-0.15, -0.37, -0.05), Vec3::new(0.125, 0.115, 0.125), Quat::IDENTITY, 4, 8, -1.0, 1.0, gunmetal);
    l_arm.push_frustum(
        Vec3::new(-0.15, -0.38, -0.06),
        Vec3::new(-0.18, -0.74, -0.20),
        Vec3::new(0.155, 0.155, 0.0),
        Vec3::new(0.135, 0.135, 0.0),
        8, true, true, teal_mid,
    );
    // Outer forearm bevel plate + glowing orange wrist vents
    l_arm.push_beveled_plate(
        Vec3::new(-0.24, -0.56, -0.13),
        Vec3::new(0.065, 0.16, 0.125),
        Quat::from_euler_yxz(0.0, 0.35, 0.10),
        0.018,
        teal_hi,
    );
    l_arm.push_box_rot(Vec3::new(-0.29, -0.56, -0.15), Vec3::new(0.012, 0.075, 0.026), Quat::from_euler_yxz(0.0, 0.35, 0.10), 0.9, 1.0, amber_glow);
    // Heavy armored palm + 3 curved claw fingers + thumb
    l_arm.push_beveled_plate(Vec3::new(-0.18, -0.79, -0.23), Vec3::new(0.10, 0.08, 0.095), Quat::from_euler_yxz(0.0, 0.25, 0.0), 0.02, gunmetal);
    for (ci, dz) in [-0.065f32, 0.0, 0.065].iter().enumerate() {
        let bx = -0.21 + (ci as f32 - 1.0).abs() * 0.015;
        l_arm.push_cone(
            Vec3::new(bx, -0.83, -0.24 + dz),
            Vec3::new(bx + 0.055, -0.99, -0.27 + dz),
            0.030,
            5,
            claw_dark,
        );
    }
    // Opposable thumb claw
    l_arm.push_cone(Vec3::new(-0.11, -0.80, -0.29), Vec3::new(-0.08, -0.93, -0.34), 0.028, 5, claw_dark);

    // ---------------------------------------------------------------------
    // 6-9. ARTICULATED THIGHS & SHIN-BOOTS (Full Knee Articulation!)
    // Thigh pivot = hip (±0.28, 0.84, 0.0); knee offset = (±0.03, -0.40, -0.02).
    // Shin-boot pivot = knee (0.0, 0.0, 0.0); boot sole rests at local y = -0.44
    // so world ground = 0.84 - 0.40 - 0.44 = 0.00 exactly!
    // ---------------------------------------------------------------------
    let build_thigh = |side: f32| -> RichMeshData {
        let mut thigh = RichMeshData::new();
        // Hip ball joint seating cleanly onto pelvis hip axle
        thigh.push_ellipsoid(Vec3::ZERO, Vec3::new(0.145, 0.145, 0.145), Quat::IDENTITY, 4, 8, -1.0, 1.0, gunmetal);
        // Massive armored thigh (y = 0.0 .. -0.40)
        thigh.push_frustum(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(side * 0.03, -0.38, -0.04),
            Vec3::new(0.18, 0.19, 0.0),
            Vec3::new(0.165, 0.175, 0.0),
            8, true, true, teal_mid,
        );
        // Sculpted outer thigh armor plate
        thigh.push_beveled_plate(
            Vec3::new(side * 0.12, -0.18, -0.02),
            Vec3::new(0.09, 0.16, 0.16),
            Quat::from_euler_yxz(0.0, 0.0, side * -0.08),
            0.024,
            teal_hi,
        );
        // Heavy dark spherical mechanical knee hinge ball at knee pivot (side * 0.03, -0.40, -0.02)
        thigh.push_ellipsoid(
            Vec3::new(side * 0.03, -0.40, -0.02),
            Vec3::new(0.145, 0.145, 0.145),
            Quat::IDENTITY,
            4, 8, -1.0, 1.0, gunmetal,
        );
        thigh
    };

    let build_shin_boot = |side: f32| -> RichMeshData {
        let mut shin = RichMeshData::new();
        // Local coordinates relative to knee offset (side * 0.03, -0.40, -0.02)
        // Protruding hexagonal knee guard + amber knee slit
        shin.push_beveled_plate(
            Vec3::new(0.0, 0.0, -0.16),
            Vec3::new(0.135, 0.125, 0.085),
            Quat::from_euler_yxz(0.0, 0.10, 0.0),
            0.028,
            teal_hi,
        );
        shin.push_box_rot(Vec3::new(0.0, -0.01, -0.248), Vec3::new(0.065, 0.018, 0.015), Quat::IDENTITY, 0.9, 1.0, amber_glow);

        // Thick flared lower shin greave (local y = 0.0 .. -0.34)
        shin.push_frustum(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(side * 0.01, -0.34, 0.01),
            Vec3::new(0.165, 0.175, 0.0),
            Vec3::new(0.205, 0.215, 0.0),
            8, true, true, teal_mid,
        );
        // Outer ankle thruster/bolt pod
        shin.push_frustum(
            Vec3::new(side * 0.13, -0.26, 0.02),
            Vec3::new(side * 0.22, -0.26, 0.02),
            Vec3::new(0.075, 0.075, 0.0),
            Vec3::new(0.065, 0.065, 0.0),
            8, true, true, gunmetal,
        );
        // Glowing orange ankle light bar on front shin
        shin.push_box_rot(Vec3::new(side * 0.01, -0.28, -0.20), Vec3::new(0.085, 0.022, 0.018), Quat::IDENTITY, 0.9, 1.0, amber_glow);

        // Heavy wide armored foot base (local y = -0.31 .. -0.44 exact!)
        shin.push_beveled_plate(Vec3::new(side * 0.01, -0.375, -0.03), Vec3::new(0.20, 0.065, 0.23), Quat::IDENTITY, 0.02, teal_dark);
        // 3 heavy splayed dark gunmetal armored boot talons pointing forward (-Z)!
        for &tx in &[-0.125f32, 0.0, 0.125] {
            let claw_base = Vec3::new(side * 0.01 + tx, -0.386, -0.22);
            let claw_tip = Vec3::new(side * 0.01 + tx * 1.28, -0.435, -0.37);
            shin.push_cone(claw_base, claw_tip, 0.054, 5, claw_dark);
        }
        // Rear heel spur (bottom at -0.385 - 0.055 = -0.440 exact!)
        shin.push_beveled_plate(Vec3::new(side * 0.01, -0.385, 0.19), Vec3::new(0.13, 0.055, 0.07), Quat::IDENTITY, 0.015, gunmetal);
        shin
    };

    BruteRigMeshes {
        pelvis,
        torso,
        head,
        right_arm_cannon: r_arm,
        left_arm: l_arm,
        left_thigh: build_thigh(-1.0),
        left_shin_boot: build_shin_boot(-1.0),
        right_thigh: build_thigh(1.0),
        right_shin_boot: build_shin_boot(1.0),
    }
}

// =========================================================================
// ENEMY 2: GILDED-OBSIDIAN SERAPHIC WINGED CONSTRUCT (Reference Image 2)
// Vertical needle-crested golden spindle helmet + glowing crimson slit eye,
// dark obsidian teardrop torso with crimson cruciform sigil + gold-edged flank
// shields, floating ruby orb joint + gold-trimmed tail fin, detached floating
// multi-segment wings with bronze-gold ruby hubs, crimson wing crests & 4
// sweeping pearl-silver layered feather blades per side!
// Coordinate system: centered around (0,0,0), facing -Z, right wing = +X.
// =========================================================================

pub fn gen_seraph_enemy_rig() -> SeraphRigMeshes {
    // True sRGB->Linear calibrated PBR palette matching Reference Image 2 under ACES Filmic!
    // Brushed antique gold (#DFBE68 -> linear), rich bronze (#9A6E36 -> linear)
    let gold_bright = MatSpec::new(Vec3::new(0.72, 0.49, 0.115), 0.90);
    let gold_bronze = MatSpec::new(Vec3::new(0.32, 0.165, 0.038), 0.88);
    // Deep charcoal-obsidian hull (#242A32 -> linear) & cool gunmetal-slate wing vanes (#3B4A58)
    let obsidian_dark = MatSpec::new(Vec3::new(0.018, 0.024, 0.034), 0.80);
    let obsidian_slate = MatSpec::new(Vec3::new(0.052, 0.078, 0.112), 0.78);
    let seam_dark = MatSpec::new(Vec3::new(0.012, 0.015, 0.020), 0.70);

    // Crisp pearl-silver / ice-steel sweeping wing blades (distinct gradation from top to bottom!)
    let silver_pearl = MatSpec::new(Vec3::new(0.60, 0.70, 0.78), 0.66);
    let silver_ice = MatSpec::new(Vec3::new(0.30, 0.39, 0.48), 0.70);
    let silver_steel = MatSpec::new(Vec3::new(0.20, 0.27, 0.35), 0.72);

    // Pure deep crimson ruby (low G/B prevents pink wash in bloom!)
    let ruby_gem = MatSpec::glow(Vec3::new(0.78, 0.012, 0.032), Vec3::new(2.75, 0.035, 0.095), 0.25);
    let ruby_core = MatSpec::glow(Vec3::new(1.0, 0.06, 0.10), Vec3::new(3.80, 0.11, 0.18), 0.15);

    // ---------------------------------------------------------------------
    // 1. GILDED NEEDLE-CRESTED SPINDLE HELMET — Pivot at (0.0, 0.26, 0.0)
    // Tracks player independently with zero gap against torso neck stalk.
    // ---------------------------------------------------------------------
    let mut head = RichMeshData::new();
    // Small obsidian neck gimbal plug seated inside torso neck socket
    head.push_ellipsoid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.048, 0.036, 0.048), Quat::IDENTITY, 3, 6, -1.0, 1.0, obsidian_dark);
    // Upper & lower faceted golden spindle cones meeting at cheek midline (local y = +0.23, world +0.49)
    head.push_frustum(
        Vec3::new(0.0, 0.01, -0.01),
        Vec3::new(0.0, 0.23, 0.0),
        Vec3::new(0.045, 0.055, 0.0),
        Vec3::new(0.165, 0.175, 0.0),
        8, true, false, gold_bright,
    );
    head.push_frustum(
        Vec3::new(0.0, 0.23, 0.0),
        Vec3::new(0.0, 0.45, 0.0),
        Vec3::new(0.165, 0.175, 0.0),
        Vec3::new(0.075, 0.080, 0.0),
        8, false, true, gold_bright,
    );
    // Tall sharp golden needle-spire horn crest rising straight up (local y = +0.43..+0.92, world +0.69..+1.18)
    head.push_cone(Vec3::new(0.0, 0.43, 0.0), Vec3::new(0.0, 0.92, 0.01), 0.078, 8, gold_bright);
    // Sculpted bronze vertical face-framing seams & cheek ear-spurs
    for sx in [-1.0f32, 1.0] {
        head.push_cone(
            Vec3::new(sx * 0.145, 0.22, 0.0),
            Vec3::new(sx * 0.215, 0.24, 0.03),
            0.036,
            5,
            gold_bronze,
        );
        head.push_box_rot(
            Vec3::new(sx * 0.068, 0.23, -0.155),
            Vec3::new(0.012, 0.135, 0.016),
            Quat::from_euler_yxz(sx * -0.25, 0.0, 0.0),
            0.75, 1.0, gold_bronze,
        );
    }
    // VERTICAL GLOWING CRIMSON RUBY EYE SLIT centered on the golden mask!
    head.push_diamond(Vec3::new(0.0, 0.24, -0.158), Vec3::new(0.054, 0.132, 0.036), Quat::IDENTITY, ruby_gem);
    head.push_diamond(Vec3::new(0.0, 0.24, -0.180), Vec3::new(0.022, 0.082, 0.018), Quat::IDENTITY, ruby_core);

    // ---------------------------------------------------------------------
    // 2. OBSIDIAN TEARDROP TORSO + CRIMSON SIGIL + FLANK SHIELDS — Pivot (0, 0, 0)
    // ---------------------------------------------------------------------
    let mut torso = RichMeshData::new();

    // Narrow dark obsidian neck stalk connecting torso cleanly up to head pivot (0.0, 0.26, 0.0)
    torso.push_frustum(
        Vec3::new(0.0, 0.16, 0.02),
        Vec3::new(0.0, 0.27, 0.0),
        Vec3::new(0.062, 0.068, 0.0),
        Vec3::new(0.048, 0.052, 0.0),
        6, true, true, obsidian_dark,
    );

    // --- Faceted Obsidian Teardrop/Shield Torso (y = -0.48..+0.18) ---
    // Upper shoulder-crest taper
    torso.push_frustum(
        Vec3::new(0.0, 0.04, 0.0),
        Vec3::new(0.0, 0.18, 0.01),
        Vec3::new(0.225, 0.215, 0.0),
        Vec3::new(0.115, 0.125, 0.0),
        8, false, true, obsidian_dark,
    );
    // Broad mid-chest obsidian hull
    torso.push_frustum(
        Vec3::new(0.0, -0.20, 0.0),
        Vec3::new(0.0, 0.04, 0.0),
        Vec3::new(0.205, 0.205, 0.0),
        Vec3::new(0.225, 0.215, 0.0),
        8, false, false, obsidian_dark,
    );
    // Lower tapered teardrop point
    torso.push_frustum(
        Vec3::new(0.0, -0.48, 0.0),
        Vec3::new(0.0, -0.20, 0.0),
        Vec3::new(0.032, 0.038, 0.0),
        Vec3::new(0.205, 0.205, 0.0),
        8, true, false, obsidian_dark,
    );
    // Gold collar trim spikes perched on upper shoulders
    for sx in [-1.0f32, 1.0] {
        torso.push_cone(
            Vec3::new(sx * 0.12, 0.10, -0.02),
            Vec3::new(sx * 0.21, 0.20, 0.02),
            0.035,
            5,
            gold_bright,
        );
    }

    // GLOWING CRIMSON CRUCIFORM / SERAPHIC CHEST RUNE (bold iconic front emblem of Image 2!)
    // Vertical crimson core spine
    torso.push_diamond(Vec3::new(0.0, -0.14, -0.202), Vec3::new(0.072, 0.265, 0.042), Quat::IDENTITY, ruby_gem);
    torso.push_diamond(Vec3::new(0.0, -0.10, -0.226), Vec3::new(0.034, 0.175, 0.022), Quat::IDENTITY, ruby_core);
    // 3 flared horizontal seraphic cross-bars curving across front chest
    let bars: [(f32, f32, f32); 3] = [
        (-0.02, 0.145, 0.036),
        (-0.13, 0.165, 0.042),
        (-0.24, 0.115, 0.030),
    ];
    for &(by, bw, bh) in &bars {
        torso.push_beveled_plate(
            Vec3::new(0.0, by, -0.208),
            Vec3::new(bw, bh, 0.024),
            Quat::IDENTITY,
            0.008,
            ruby_gem,
        );
    }
    // Mirror smaller ruby spine crystal on back too so rear views stay striking
    torso.push_diamond(Vec3::new(0.0, -0.12, 0.205), Vec3::new(0.055, 0.21, 0.032), Quat::IDENTITY, ruby_gem);

    // --- Twin Concave Gold-Trimmed Flank Winglet Shields hugging torso sides ---
    for sx in [-1.0f32, 1.0] {
        let flank_stations = [
            (Vec3::new(sx * 0.20, -0.34, -0.05), Vec3::new(0.0, 0.0, 1.0), 0.13, 0.022),
            (Vec3::new(sx * 0.28, -0.22, -0.03), Vec3::new(0.0, 0.0, 1.0), 0.15, 0.024),
            (Vec3::new(sx * 0.30, -0.08, -0.01), Vec3::new(0.0, 0.0, 1.0), 0.16, 0.024),
            (Vec3::new(sx * 0.24, 0.02, 0.01), Vec3::new(0.0, 0.0, 1.0), 0.11, 0.020),
        ];
        torso.push_curved_blade(&flank_stations, obsidian_slate, Some(seam_dark));
        // Gleaming gold trim edging along top & front border of each flank shield
        torso.push_box_rot(
            Vec3::new(sx * 0.285, -0.15, -0.165),
            Vec3::new(0.018, 0.175, 0.018),
            Quat::from_euler_yxz(0.0, 0.0, sx * -0.10),
            0.85, 1.0, gold_bright,
        );
        torso.push_box_rot(
            Vec3::new(sx * 0.265, 0.015, -0.02),
            Vec3::new(0.022, 0.018, 0.135),
            Quat::from_euler_yxz(0.0, 0.0, sx * 0.35),
            0.85, 1.0, gold_bright,
        );
    }

    // ---------------------------------------------------------------------
    // 3. UPPER FLOATING TAIL VANE — Pivot at (0.0, -0.54, 0.0)
    // Floating glowing ruby orb joint + gold arched collar + upper tail vane
    // ---------------------------------------------------------------------
    let mut tail_upper = RichMeshData::new();
    // Floating glowing ruby sphere joint centered at pivot
    tail_upper.push_diamond(Vec3::ZERO, Vec3::new(0.064, 0.068, 0.064), Quat::IDENTITY, ruby_gem);
    tail_upper.push_diamond(Vec3::ZERO, Vec3::new(0.034, 0.038, 0.072), Quat::IDENTITY, ruby_core);
    // Golden arched collar below ruby joint
    tail_upper.push_beveled_plate(Vec3::new(0.0, -0.10, 0.0), Vec3::new(0.082, 0.028, 0.042), Quat::IDENTITY, 0.008, gold_bright);
    // Upper tapered dark-slate tail vane extending cleanly to tail_lower pivot (0.0, -0.26, 0.02)
    let tail_upper_stations = [
        (Vec3::new(0.0, -0.11, 0.0), Vec3::X, 0.095, 0.026),
        (Vec3::new(0.0, -0.19, 0.012), Vec3::X, 0.106, 0.025),
        (Vec3::new(0.0, -0.27, 0.020), Vec3::X, 0.098, 0.022),
    ];
    tail_upper.push_curved_blade(&tail_upper_stations, obsidian_slate, Some(seam_dark));
    // Gleaming gold trim edging flanking upper tail vane
    for sx in [-1.0f32, 1.0] {
        tail_upper.push_box_rot(
            Vec3::new(sx * 0.098, -0.19, 0.012),
            Vec3::new(0.014, 0.075, 0.016),
            Quat::from_euler_yxz(0.0, -0.12, 0.0),
            0.85, 1.0, gold_bright,
        );
    }

    // ---------------------------------------------------------------------
    // 4. LOWER WHIP TAIL BLADE — Pivot at (0.0, -0.26, 0.02) relative to tail_upper
    // Trails smoothly with secondary wave motion; zero gap at articulation joint!
    // ---------------------------------------------------------------------
    let mut tail_lower = RichMeshData::new();
    // Ornate ruby/gold hinge jewel locking upper & lower tail vanes together
    tail_lower.push_beveled_plate(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.088, 0.020, 0.028), Quat::IDENTITY, 0.006, gold_bronze);
    tail_lower.push_diamond(Vec3::new(0.0, 0.0, -0.022), Vec3::new(0.026, 0.028, 0.018), Quat::IDENTITY, ruby_gem);
    // Lower tapered dark-slate feather whip blade (extends 0.30m down to world y = -1.10)
    let tail_lower_stations = [
        (Vec3::new(0.0, 0.01, 0.0), Vec3::X, 0.098, 0.022),
        (Vec3::new(0.0, -0.08, 0.006), Vec3::X, 0.090, 0.020),
        (Vec3::new(0.0, -0.18, 0.014), Vec3::X, 0.062, 0.015),
        (Vec3::new(0.0, -0.30, 0.024), Vec3::X, 0.012, 0.008),
    ];
    tail_lower.push_curved_blade(&tail_lower_stations, obsidian_slate, Some(seam_dark));
    // Crisp gleaming gold trim along both outer edges of the lower whip blade
    for sx in [-1.0f32, 1.0] {
        tail_lower.push_cone(
            Vec3::new(sx * 0.095, -0.01, 0.0),
            Vec3::new(sx * 0.012, -0.31, 0.024),
            0.017,
            4,
            gold_bright,
        );
    }

    // ---------------------------------------------------------------------
    // 3. FLOATING INNER & MID WING SEGMENTS (Pivoted at (±0.36, -0.02, 0.02))
    // ---------------------------------------------------------------------
    let build_inner_wing = |side: f32| -> RichMeshData {
        let mut w = RichMeshData::new();
        // Segment A: Inner shoulder-winglet vane (dark slate + floating ruby crystal + gold crest)
        let seg_a = [
            (Vec3::new(side * 0.06, -0.04, 0.0), Vec3::new(0.0, 1.0, 0.0), 0.12, 0.022),
            (Vec3::new(side * 0.18, -0.01, 0.01), Vec3::new(0.0, 1.0, 0.0), 0.145, 0.024),
            (Vec3::new(side * 0.28, -0.09, 0.02), Vec3::new(side * -0.3, 1.0, 0.0), 0.115, 0.020),
        ];
        w.push_curved_blade(&seg_a, obsidian_slate, Some(seam_dark));
        // Gold top arch border on Segment A
        w.push_beveled_plate(
            Vec3::new(side * 0.16, 0.11, 0.0),
            Vec3::new(0.11, 0.024, 0.032),
            Quat::from_euler_yxz(0.0, 0.0, side * -0.18),
            0.007,
            gold_bright,
        );
        // Floating glowing crimson ruby crystal nestled inside inner wing notch!
        w.push_diamond(Vec3::new(side * 0.14, 0.03, -0.02), Vec3::new(0.065, 0.065, 0.048), Quat::IDENTITY, ruby_gem);
        w.push_diamond(Vec3::new(side * 0.14, 0.03, -0.045), Vec3::new(0.032, 0.032, 0.028), Quat::IDENTITY, ruby_core);

        // Clean floating gap between x = 0.28 and x = 0.36!
        // Segment B: Curved Mid Wing-Bridge Fan with prominent arched gold leading rim!
        let seg_b = [
            (Vec3::new(side * 0.36, -0.10, 0.02), Vec3::new(side * -0.25, 1.0, 0.0), 0.135, 0.024),
            (Vec3::new(side * 0.48, -0.03, 0.03), Vec3::new(side * -0.12, 1.0, 0.0), 0.165, 0.026),
            (Vec3::new(side * 0.61, 0.07, 0.03), Vec3::new(side * 0.05, 1.0, 0.0), 0.135, 0.024),
        ];
        w.push_curved_blade(&seg_b, obsidian_slate, Some(seam_dark));
        // Broad gleaming gold arch collar crowning Segment B
        let gold_arch = [
            (Vec3::new(side * 0.35, 0.03, 0.01), Vec3::new(side * -0.20, 1.0, 0.0), 0.048, 0.030),
            (Vec3::new(side * 0.48, 0.12, 0.02), Vec3::new(side * -0.08, 1.0, 0.0), 0.056, 0.032),
            (Vec3::new(side * 0.62, 0.19, 0.02), Vec3::new(side * 0.08, 1.0, 0.0), 0.048, 0.030),
        ];
        w.push_curved_blade(&gold_arch, gold_bright, None);
        w
    };

    // ---------------------------------------------------------------------
    // 4. GRAND OUTER WING HUB + CRIMSON CREST + 4 SWEEPING SILVER FEATHERS
    // Pivoted at (±1.04, +0.16, +0.05) — flaps dynamically in flight!
    // ---------------------------------------------------------------------
    let build_outer_wing = |side: f32| -> RichMeshData {
        let mut w = RichMeshData::new();

        // Circular bronze-gold hub collar ring
        w.push_frustum(
            Vec3::new(0.0, 0.0, -0.042),
            Vec3::new(0.0, 0.0, 0.048),
            Vec3::new(0.165, 0.165, 0.0),
            Vec3::new(0.165, 0.165, 0.0),
            12, true, true, gold_bronze,
        );
        // Bright gold outer hub bezel ring
        w.push_frustum(
            Vec3::new(0.0, 0.0, -0.050),
            Vec3::new(0.0, 0.0, 0.054),
            Vec3::new(0.132, 0.132, 0.0),
            Vec3::new(0.132, 0.132, 0.0),
            12, true, true, gold_bright,
        );
        // Prominent glowing faceted crimson ruby orb inlaid right inside the wing hub!
        w.push_ellipsoid(Vec3::new(0.0, 0.0, -0.004), Vec3::new(0.105, 0.105, 0.072), Quat::IDENTITY, 4, 8, -1.0, 1.0, ruby_gem);
        w.push_ellipsoid(Vec3::new(0.0, 0.0, -0.056), Vec3::new(0.056, 0.056, 0.028), Quat::IDENTITY, 3, 6, -1.0, 1.0, ruby_core);

        // Swept angular CRIMSON CRYSTAL WING-CREST guarding the leading edge of the outer wing!
        let crest_stations = [
            (Vec3::new(side * -0.05, 0.14, -0.01), Vec3::new(side * -0.35, 0.94, 0.0), 0.042, 0.026),
            (Vec3::new(side * 0.09, 0.21, 0.0), Vec3::new(side * -0.45, 0.89, 0.0), 0.068, 0.032),
            (Vec3::new(side * 0.24, 0.26, 0.02), Vec3::new(side * -0.45, 0.89, 0.0), 0.052, 0.026),
            (Vec3::new(side * 0.36, 0.29, 0.03), Vec3::new(side * -0.45, 0.89, 0.0), 0.012, 0.010),
        ];
        w.push_curved_blade(&crest_stations, ruby_gem, None);
        // Dark obsidian & gold trim bracket locking the crimson crest onto the hub
        w.push_beveled_plate(
            Vec3::new(side * 0.08, 0.16, 0.0),
            Vec3::new(0.14, 0.024, 0.042),
            Quat::from_euler_yxz(0.0, 0.0, side * 0.34),
            0.008,
            obsidian_dark,
        );

        // --- 4 ICONIC SWEEPING PEARL-SILVER PRIMARY FEATHER BLADES ---
        // Feather 1: Grand Top Scimitar Primary (bright pearl-white/ice-silver, sweeps boldly UP & OUT!)
        let f1 = [
            (Vec3::new(side * 0.10, 0.12, 0.02), Vec3::new(side * -0.35, 0.93, 0.0), 0.082, 0.020),
            (Vec3::new(side * 0.32, 0.21, 0.04), Vec3::new(side * -0.42, 0.90, 0.0), 0.102, 0.022),
            (Vec3::new(side * 0.56, 0.35, 0.07), Vec3::new(side * -0.52, 0.85, 0.0), 0.108, 0.020),
            (Vec3::new(side * 0.78, 0.55, 0.10), Vec3::new(side * -0.64, 0.77, 0.0), 0.095, 0.018),
            (Vec3::new(side * 0.95, 0.79, 0.14), Vec3::new(side * -0.74, 0.67, 0.0), 0.056, 0.014),
            (Vec3::new(side * 1.04, 0.96, 0.16), Vec3::new(side * -0.78, 0.62, 0.0), 0.010, 0.006),
        ];
        w.push_curved_blade(&f1, silver_pearl, Some(seam_dark));

        // Feather 2: Upper-Mid Swept Primary (parallel sweep just below Feather 1, cool silver-ice)
        let f2 = [
            (Vec3::new(side * 0.11, 0.02, 0.03), Vec3::new(side * -0.25, 0.96, 0.0), 0.078, 0.019),
            (Vec3::new(side * 0.34, 0.08, 0.05), Vec3::new(side * -0.32, 0.94, 0.0), 0.096, 0.020),
            (Vec3::new(side * 0.58, 0.19, 0.08), Vec3::new(side * -0.44, 0.90, 0.0), 0.096, 0.018),
            (Vec3::new(side * 0.80, 0.35, 0.11), Vec3::new(side * -0.56, 0.83, 0.0), 0.074, 0.015),
            (Vec3::new(side * 0.96, 0.52, 0.14), Vec3::new(side * -0.66, 0.75, 0.0), 0.012, 0.006),
        ];
        w.push_curved_blade(&f2, silver_ice, Some(seam_dark));

        // Feather 3: Lower-Mid Fanning Secondary Feather (radiates outward-slightly-down)
        let f3 = [
            (Vec3::new(side * 0.09, -0.07, 0.03), Vec3::new(side * -0.10, 0.99, 0.0), 0.072, 0.018),
            (Vec3::new(side * 0.30, -0.08, 0.05), Vec3::new(side * -0.06, 0.99, 0.0), 0.084, 0.018),
            (Vec3::new(side * 0.52, -0.06, 0.07), Vec3::new(side * -0.02, 1.00, 0.0), 0.076, 0.016),
            (Vec3::new(side * 0.72, -0.01, 0.09), Vec3::new(side * -0.10, 0.99, 0.0), 0.044, 0.012),
            (Vec3::new(side * 0.80, 0.02, 0.10), Vec3::new(side * -0.12, 0.99, 0.0), 0.010, 0.006),
        ];
        w.push_curved_blade(&f3, silver_pearl, Some(seam_dark));

        // Feather 4: Bottom Splayed Tertiary Feather (fans boldly downward & outward)
        let f4 = [
            (Vec3::new(side * 0.04, -0.13, 0.03), Vec3::new(side * 0.38, 0.92, 0.0), 0.064, 0.016),
            (Vec3::new(side * 0.21, -0.23, 0.05), Vec3::new(side * 0.48, 0.87, 0.0), 0.076, 0.017),
            (Vec3::new(side * 0.39, -0.35, 0.07), Vec3::new(side * 0.56, 0.83, 0.0), 0.068, 0.015),
            (Vec3::new(side * 0.54, -0.46, 0.09), Vec3::new(side * 0.60, 0.80, 0.0), 0.012, 0.006),
        ];
        w.push_curved_blade(&f4, silver_steel, Some(seam_dark));

        w
    };

    SeraphRigMeshes {
        head,
        torso,
        tail_upper,
        tail_lower,
        left_wing_inner: build_inner_wing(-1.0),
        right_wing_inner: build_inner_wing(1.0),
        left_wing_outer: build_outer_wing(-1.0),
        right_wing_outer: build_outer_wing(1.0),
    }
}
