use slab_math::Vec3;

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub ao: f32,
}

#[derive(Clone, Debug)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

impl MeshData {
    pub fn new() -> Self {
        Self { vertices: Vec::new(), indices: Vec::new() }
    }

    pub fn push_box(&mut self, center: Vec3, half: Vec3, ao_bottom: f32, ao_top: f32) {
        let faces: [(Vec3, Vec3, Vec3, f32, f32); 6] = [
            // +X
            (Vec3::X, Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, -1.0), ao_bottom, ao_top),
            // -X
            (-Vec3::X, Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0), ao_bottom, ao_top),
            // +Y
            (Vec3::Y, Vec3::new(0.0, 0.0, -1.0), Vec3::new(1.0, 0.0, 0.0), ao_top, ao_top),
            // -Y
            (-Vec3::Y, Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0), ao_bottom, ao_bottom),
            // +Z
            (Vec3::Z, Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 0.0, 0.0), ao_bottom, ao_top),
            // -Z
            (-Vec3::Z, Vec3::new(0.0, 1.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), ao_bottom, ao_top),
        ];
        for (n, up, right, a0, a1) in faces {
            let base = self.vertices.len() as u16;
            let fc = center + n.mul_vec(half);
            let r = right.mul_vec(half);
            let u = up.mul_vec(half);
            let v0 = fc - r - u;
            let v1 = fc + r - u;
            let v2 = fc + r + u;
            let v3 = fc - r + u;
            self.vertices.push(Vertex { pos: v0.to_array(), normal: n.to_array(), ao: a0 });
            self.vertices.push(Vertex { pos: v1.to_array(), normal: n.to_array(), ao: a0 });
            self.vertices.push(Vertex { pos: v2.to_array(), normal: n.to_array(), ao: a1 });
            self.vertices.push(Vertex { pos: v3.to_array(), normal: n.to_array(), ao: a1 });
            self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    pub fn push_cylinder(&mut self, center: Vec3, axis: Vec3, radius: f32, half_len: f32, segs: u16) {
        let a = axis.normalized();
        let ref_up = if a.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let t = a.cross(ref_up).normalized();
        let b = a.cross(t).normalized();

        let base_side = self.vertices.len() as u16;
        for i in 0..=segs {
            let ang = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let dir = t * ang.cos() + b * ang.sin();
            let p0 = center - a * half_len + dir * radius;
            let p1 = center + a * half_len + dir * radius;
            self.vertices.push(Vertex { pos: p0.to_array(), normal: dir.to_array(), ao: 0.78 });
            self.vertices.push(Vertex { pos: p1.to_array(), normal: dir.to_array(), ao: 1.0 });
        }
        for i in 0..segs {
            let k = base_side + i * 2;
            self.indices.extend_from_slice(&[k, k + 2, k + 3, k, k + 3, k + 1]);
        }

        for sign in [-1.0f32, 1.0f32] {
            let n = a * sign;
            let c_pos = center + n * half_len;
            let c_idx = self.vertices.len() as u16;
            self.vertices.push(Vertex { pos: c_pos.to_array(), normal: n.to_array(), ao: 0.95 });
            for i in 0..=segs {
                let ang = (i as f32 / segs as f32) * std::f32::consts::TAU;
                let dir = t * ang.cos() + b * ang.sin();
                let p = c_pos + dir * radius;
                self.vertices.push(Vertex { pos: p.to_array(), normal: n.to_array(), ao: 0.85 });
            }
            for i in 0..segs {
                let p1 = c_idx + 1 + i;
                let p2 = c_idx + 1 + i + 1;
                if sign > 0.0 {
                    self.indices.extend_from_slice(&[c_idx, p1, p2]);
                } else {
                    self.indices.extend_from_slice(&[c_idx, p2, p1]);
                }
            }
        }
    }

    pub fn push_octahedron(&mut self, center: Vec3, radius: f32, stretch_y: f32) {
        let top = center + Vec3::new(0.0, radius * stretch_y, 0.0);
        let bot = center - Vec3::new(0.0, radius * stretch_y, 0.0);
        let ring = [
            center + Vec3::new(radius, 0.0, 0.0),
            center + Vec3::new(0.0, 0.0, -radius),
            center + Vec3::new(-radius, 0.0, 0.0),
            center + Vec3::new(0.0, 0.0, radius),
        ];
        for i in 0..4 {
            let p0 = ring[i];
            let p1 = ring[(i + 1) % 4];
            let nu = (p1 - top).cross(p0 - top).normalized();
            let bu = self.vertices.len() as u16;
            self.vertices.push(Vertex { pos: top.to_array(), normal: nu.to_array(), ao: 1.0 });
            self.vertices.push(Vertex { pos: p0.to_array(), normal: nu.to_array(), ao: 0.82 });
            self.vertices.push(Vertex { pos: p1.to_array(), normal: nu.to_array(), ao: 0.82 });
            self.indices.extend_from_slice(&[bu, bu + 1, bu + 2]);

            let nb = (p0 - bot).cross(p1 - bot).normalized();
            let bb = self.vertices.len() as u16;
            self.vertices.push(Vertex { pos: bot.to_array(), normal: nb.to_array(), ao: 0.55 });
            self.vertices.push(Vertex { pos: p1.to_array(), normal: nb.to_array(), ao: 0.78 });
            self.vertices.push(Vertex { pos: p0.to_array(), normal: nb.to_array(), ao: 0.78 });
            self.indices.extend_from_slice(&[bb, bb + 1, bb + 2]);
        }
    }
}

pub fn gen_unit_cube_mesh() -> MeshData {
    let mut m = MeshData::new();
    m.push_box(Vec3::ZERO, Vec3::splat(0.5), 0.72, 1.0);
    m
}

/// Slightly beveled brutalist slab cube (half-extent 0.5) so edges catch crisp skylight highlights.
pub fn gen_chamfered_slab_mesh(chamfer: f32) -> MeshData {
    let mut m = MeshData::new();
    let h = 0.5;
    let c = chamfer.clamp(0.01, 0.08);
    let inner = h - c;
    m.push_box(Vec3::ZERO, Vec3::new(inner, h, inner), 0.72, 1.0);
    m.push_box(Vec3::ZERO, Vec3::new(h, inner, inner), 0.68, 0.96);
    m.push_box(Vec3::ZERO, Vec3::new(inner, inner, h), 0.68, 0.96);
    m
}

/// Articulated high-detail brutalist heavy handcannon: (frame_mesh, rotating_6_shot_cylinder).
/// Points along -Z in view space.
pub fn gen_revolver_meshes() -> (MeshData, MeshData) {
    let mut frame = MeshData::new();
    // Main heavy machined barrel shroud
    frame.push_box(Vec3::new(0.0, 0.032, -0.265), Vec3::new(0.027, 0.034, 0.195), 0.62, 1.0);
    // Side bevel armor plates along barrel
    frame.push_box(Vec3::new(0.0, 0.032, -0.255), Vec3::new(0.031, 0.022, 0.175), 0.55, 0.92);
    // Heavy octagonal muzzle crown & bore recess
    frame.push_cylinder(Vec3::new(0.0, 0.036, -0.468), Vec3::Z, 0.024, 0.016, 8);
    // Ventilated upper sight rib (4 bridge posts creating cool machined cooling vents)
    frame.push_box(Vec3::new(0.0, 0.080, -0.250), Vec3::new(0.013, 0.008, 0.195), 0.82, 1.0);
    for &pz in &[-0.11f32, -0.20, -0.29, -0.38] {
        frame.push_box(Vec3::new(0.0, 0.070, pz), Vec3::new(0.011, 0.007, 0.014), 0.50, 0.85);
    }
    // Front iron blade sight & twin rear sight ears
    frame.push_box(Vec3::new(0.0, 0.097, -0.425), Vec3::new(0.006, 0.014, 0.014), 0.90, 1.0);
    frame.push_box(Vec3::new(-0.018, 0.078, 0.025), Vec3::new(0.006, 0.012, 0.016), 0.78, 1.0);
    frame.push_box(Vec3::new(0.018, 0.078, 0.025), Vec3::new(0.006, 0.012, 0.016), 0.78, 1.0);
    // Underlug recoil compensator + extractor shroud
    frame.push_box(Vec3::new(0.0, -0.012, -0.295), Vec3::new(0.020, 0.017, 0.140), 0.52, 0.84);
    frame.push_cylinder(Vec3::new(0.0, -0.014, -0.210), Vec3::Z, 0.011, 0.095, 8);
    // Rear receiver bridge, recoil shield & sculpted hammer spur
    frame.push_box(Vec3::new(0.0, 0.048, -0.015), Vec3::new(0.032, 0.025, 0.068), 0.65, 0.96);
    frame.push_box(Vec3::new(0.0, 0.015, 0.032), Vec3::new(0.035, 0.048, 0.018), 0.58, 0.92);
    frame.push_box(Vec3::new(0.0, 0.076, 0.056), Vec3::new(0.011, 0.022, 0.020), 0.76, 1.0);
    // Bottom receiver frame under cylinder
    frame.push_box(Vec3::new(0.0, -0.042, -0.022), Vec3::new(0.026, 0.014, 0.078), 0.52, 0.80);
    // Heavy grip block + side rubberized wrap plates + steel pommel
    frame.push_box(Vec3::new(0.0, -0.106, 0.066), Vec3::new(0.022, 0.084, 0.036), 0.48, 0.80);
    frame.push_box(Vec3::new(0.0, -0.108, 0.068), Vec3::new(0.027, 0.066, 0.028), 0.42, 0.72);
    frame.push_box(Vec3::new(0.0, -0.192, 0.070), Vec3::new(0.026, 0.010, 0.040), 0.55, 0.85);
    // Trigger guard rail & trigger
    frame.push_box(Vec3::new(0.0, -0.078, -0.015), Vec3::new(0.011, 0.006, 0.048), 0.58, 0.82);
    frame.push_box(Vec3::new(0.0, -0.060, -0.058), Vec3::new(0.011, 0.018, 0.006), 0.58, 0.82);
    frame.push_box(Vec3::new(0.0, -0.058, 0.004), Vec3::new(0.006, 0.016, 0.007), 0.70, 0.90);

    // 6-shot rotating fluted brass cylinder (16-segment smooth outer core + 6 chamber flutes + axle)
    let mut cyl = MeshData::new();
    cyl.push_cylinder(Vec3::ZERO, Vec3::Z, 0.039, 0.048, 16);
    cyl.push_cylinder(Vec3::ZERO, Vec3::Z, 0.014, 0.056, 8);
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * std::f32::consts::TAU;
        let offset = Vec3::new(ang.cos() * 0.0265, ang.sin() * 0.0265, 0.0);
        cyl.push_cylinder(offset, Vec3::Z, 0.0115, 0.051, 8);
    }
    (frame, cyl)
}

pub fn gen_core_relay_mesh() -> MeshData {
    let mut m = MeshData::new();
    // Central energy core crystal
    m.push_octahedron(Vec3::ZERO, 0.64, 1.42);
    // Heavy brutalist top/bottom containment caps
    m.push_cylinder(Vec3::new(0.0, -0.96, 0.0), Vec3::Y, 0.54, 0.16, 10);
    m.push_cylinder(Vec3::new(0.0, 0.96, 0.0), Vec3::Y, 0.44, 0.14, 10);
    // 4 vertical stabilizer pylon fins framing the reactor core
    for &(sx, sz) in &[(0.72f32, 0.0f32), (-0.72, 0.0), (0.0, 0.72), (0.0, -0.72)] {
        let hx = if sx.abs() > 0.1 { 0.07 } else { 0.14 };
        let hz = if sz.abs() > 0.1 { 0.07 } else { 0.14 };
        m.push_box(Vec3::new(sx, 0.0, sz), Vec3::new(hx, 0.68, hz), 0.55, 0.95);
    }
    m
}

pub fn gen_drone_mesh() -> MeshData {
    let mut m = MeshData::new();
    // Angular armored core chassis
    m.push_octahedron(Vec3::ZERO, 0.58, 0.88);
    m.push_box(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.46, 0.22, 0.44), 0.62, 0.96);
    // Twin shrouded vector-thruster wing pods
    m.push_box(Vec3::new(0.70, 0.04, 0.02), Vec3::new(0.24, 0.11, 0.36), 0.66, 1.0);
    m.push_box(Vec3::new(-0.70, 0.04, 0.02), Vec3::new(0.24, 0.11, 0.36), 0.66, 1.0);
    m.push_cylinder(Vec3::new(0.70, -0.10, 0.02), Vec3::Y, 0.14, 0.08, 8);
    m.push_cylinder(Vec3::new(-0.70, -0.10, 0.02), Vec3::Y, 0.14, 0.08, 8);
    // Front optics turret visor
    m.push_box(Vec3::new(0.0, -0.02, -0.58), Vec3::new(0.22, 0.12, 0.14), 0.85, 1.0);
    m
}

pub fn gen_stalker_mesh() -> MeshData {
    let mut m = MeshData::new();
    // Articulated armored legs + knee plates
    for sx in [-0.22f32, 0.22f32] {
        m.push_box(Vec3::new(sx, 0.48, 0.0), Vec3::new(0.13, 0.48, 0.14), 0.50, 0.85);
        m.push_box(Vec3::new(sx, 0.54, -0.12), Vec3::new(0.11, 0.13, 0.07), 0.72, 1.0);
        m.push_box(Vec3::new(sx, 0.06, -0.06), Vec3::new(0.15, 0.07, 0.22), 0.45, 0.75);
    }
    // Pelvis + heavy brutalist ribbed torso carapace
    m.push_box(Vec3::new(0.0, 0.94, 0.0), Vec3::new(0.32, 0.12, 0.20), 0.58, 0.85);
    m.push_box(Vec3::new(0.0, 1.28, 0.0), Vec3::new(0.42, 0.34, 0.24), 0.70, 1.0);
    m.push_box(Vec3::new(0.0, 1.32, -0.22), Vec3::new(0.28, 0.22, 0.08), 0.78, 1.0);
    // Angular pauldrons
    m.push_box(Vec3::new(-0.55, 1.46, 0.0), Vec3::new(0.17, 0.19, 0.23), 0.72, 1.0);
    m.push_box(Vec3::new(0.55, 1.46, 0.0), Vec3::new(0.17, 0.19, 0.23), 0.72, 1.0);
    // Monolith helmet + visor crest
    m.push_box(Vec3::new(0.0, 1.78, -0.02), Vec3::new(0.21, 0.18, 0.22), 0.80, 1.0);
    m.push_box(Vec3::new(0.0, 1.80, -0.20), Vec3::new(0.18, 0.07, 0.06), 0.90, 1.0);
    // Left stabilizer arm & right rail-weapon arm
    m.push_box(Vec3::new(-0.52, 1.10, -0.10), Vec3::new(0.10, 0.28, 0.12), 0.62, 0.90);
    m.push_box(Vec3::new(0.46, 1.18, -0.46), Vec3::new(0.09, 0.09, 0.40), 0.74, 0.98);
    m
}

pub fn gen_rubble_chunk_mesh(variant: u8) -> MeshData {
    let mut m = MeshData::new();
    let v = (variant as f32) * 0.12;
    m.push_box(Vec3::ZERO, Vec3::new(0.5, 0.36 + v * 0.2, 0.44), 0.6, 0.95);
    m.push_box(Vec3::new(0.18, 0.16, -0.10), Vec3::new(0.26, 0.22, 0.26), 0.7, 1.0);
    m
}

// =========================================================================
// DIEGETIC BUNKER OBSERVATION DECK MESHES (Title / Lobby / Settings Frame)
// =========================================================================

/// Angled Soviet-brutalist industrial control desk console spanning the foreground of the Observation Bay.
pub fn gen_console_desk_mesh() -> MeshData {
    let mut m = MeshData::new();
    // Main heavy slanted steel control chassis
    m.push_box(Vec3::new(0.0, -0.22, 0.0), Vec3::new(3.8, 0.28, 0.65), 0.40, 0.88);
    // Raised upper instrument bezel lip
    m.push_box(Vec3::new(0.0, 0.09, -0.32), Vec3::new(3.75, 0.10, 0.24), 0.55, 0.95);
    // 5 recessed analog instrumentation modules with raised divider ribs
    for i in -2..=2 {
        let x = i as f32 * 1.25;
        m.push_box(Vec3::new(x, 0.09, 0.02), Vec3::new(0.06, 0.10, 0.54), 0.50, 0.92);
        // Circular analog pressure/frequency dial bezel
        m.push_cylinder(Vec3::new(x + 0.42, 0.09, 0.08), Vec3::Y, 0.16, 0.04, 12);
        // Rotary control knob
        m.push_cylinder(Vec3::new(x + 0.82, 0.10, 0.16), Vec3::Y, 0.075, 0.055, 10);
    }
    m
}

/// Vintage brutalist CRT telemetry monitor housing mounted along the upper observation bay wall.
pub fn gen_monitor_mesh() -> MeshData {
    let mut m = MeshData::new();
    // Outer heavy steel CRT casing
    m.push_box(Vec3::ZERO, Vec3::new(0.46, 0.34, 0.28), 0.45, 0.88);
    // Beveled front hood rim
    m.push_box(Vec3::new(0.0, 0.30, 0.26), Vec3::new(0.46, 0.04, 0.08), 0.55, 0.95);
    m.push_box(Vec3::new(0.0, -0.30, 0.26), Vec3::new(0.46, 0.04, 0.08), 0.55, 0.95);
    m.push_box(Vec3::new(-0.42, 0.0, 0.26), Vec3::new(0.04, 0.30, 0.08), 0.55, 0.95);
    m.push_box(Vec3::new(0.42, 0.0, 0.26), Vec3::new(0.04, 0.30, 0.08), 0.55, 0.95);
    // Mounting bracket arm
    m.push_box(Vec3::new(0.0, 0.42, -0.05), Vec3::new(0.10, 0.12, 0.10), 0.40, 0.78);
    m
}

/// Overhead circular brutalist bunker skylight / lamp housing with directional industrial fins.
pub fn gen_lamp_fixture_mesh() -> MeshData {
    let mut m = MeshData::new();
    m.push_cylinder(Vec3::new(0.0, 0.12, 0.0), Vec3::Y, 0.92, 0.10, 18);
    m.push_cylinder(Vec3::new(0.0, -0.02, 0.0), Vec3::Y, 0.74, 0.06, 18);
    // Twin side suspension clamps (silhouetted dramatically against the overhead glow)
    m.push_box(Vec3::new(-0.98, -0.05, 0.15), Vec3::new(0.16, 0.18, 0.14), 0.35, 0.72);
    m.push_box(Vec3::new(0.98, -0.05, 0.15), Vec3::new(0.16, 0.18, 0.14), 0.35, 0.72);
    m
}
