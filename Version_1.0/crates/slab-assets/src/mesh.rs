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
            // Counter-clockwise winding viewed from outside along +n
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

        // Caps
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
    // Build a crisp multi-band architectural slab with recessed bottom AO
    m.push_box(Vec3::ZERO, Vec3::new(inner, h, inner), 0.72, 1.0);
    m.push_box(Vec3::ZERO, Vec3::new(h, inner, inner), 0.68, 0.96);
    m.push_box(Vec3::ZERO, Vec3::new(inner, inner, h), 0.68, 0.96);
    m
}

/// Articulated brutalist heavy handcannon: (frame_mesh, rotating_6_shot_cylinder).
/// Points along -Z in view space.
pub fn gen_revolver_meshes() -> (MeshData, MeshData) {
    let mut frame = MeshData::new();
    // Heavy squared-off brutalist barrel shroud
    frame.push_box(Vec3::new(0.0, 0.032, -0.26), Vec3::new(0.028, 0.038, 0.19), 0.65, 1.0);
    // Upper sight rib with front post
    frame.push_box(Vec3::new(0.0, 0.075, -0.25), Vec3::new(0.014, 0.010, 0.18), 0.8, 1.0);
    frame.push_box(Vec3::new(0.0, 0.092, -0.405), Vec3::new(0.008, 0.014, 0.010), 0.9, 1.0);
    // Underlug recoil compensator block
    frame.push_box(Vec3::new(0.0, -0.012, -0.30), Vec3::new(0.022, 0.018, 0.13), 0.55, 0.85);
    // Rear receiver bridge & hammer
    frame.push_box(Vec3::new(0.0, 0.048, -0.02), Vec3::new(0.030, 0.026, 0.065), 0.65, 0.95);
    frame.push_box(Vec3::new(0.0, 0.072, 0.045), Vec3::new(0.012, 0.022, 0.022), 0.75, 1.0);
    // Bottom receiver frame under cylinder
    frame.push_box(Vec3::new(0.0, -0.038, -0.02), Vec3::new(0.028, 0.014, 0.075), 0.55, 0.8);
    // Angled heavy grip block
    frame.push_box(Vec3::new(0.0, -0.105, 0.065), Vec3::new(0.024, 0.085, 0.038), 0.5, 0.8);
    // Trigger guard rail
    frame.push_box(Vec3::new(0.0, -0.072, -0.015), Vec3::new(0.012, 0.006, 0.045), 0.6, 0.8);

    // 6-shot rotating fluted brass cylinder (centered at local origin for clean spinning)
    let mut cyl = MeshData::new();
    cyl.push_cylinder(Vec3::ZERO, Vec3::Z, 0.040, 0.048, 12);
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * std::f32::consts::TAU;
        let offset = Vec3::new(ang.cos() * 0.026, ang.sin() * 0.026, 0.0);
        cyl.push_cylinder(offset, Vec3::Z, 0.011, 0.052, 6);
    }
    (frame, cyl)
}

pub fn gen_core_relay_mesh() -> MeshData {
    let mut m = MeshData::new();
    m.push_octahedron(Vec3::ZERO, 0.68, 1.45);
    m.push_cylinder(Vec3::new(0.0, -0.95, 0.0), Vec3::Y, 0.48, 0.16, 8);
    m.push_cylinder(Vec3::new(0.0, 0.95, 0.0), Vec3::Y, 0.36, 0.12, 8);
    m
}

pub fn gen_drone_mesh() -> MeshData {
    let mut m = MeshData::new();
    m.push_octahedron(Vec3::ZERO, 0.62, 0.92);
    m.push_box(Vec3::new(0.68, 0.0, 0.0), Vec3::new(0.24, 0.10, 0.35), 0.7, 1.0);
    m.push_box(Vec3::new(-0.68, 0.0, 0.0), Vec3::new(0.24, 0.10, 0.35), 0.7, 1.0);
    m.push_box(Vec3::new(0.0, 0.0, -0.58), Vec3::new(0.18, 0.12, 0.14), 0.8, 1.0);
    m
}

pub fn gen_stalker_mesh() -> MeshData {
    let mut m = MeshData::new();
    // Legs
    m.push_box(Vec3::new(-0.22, 0.48, 0.0), Vec3::new(0.14, 0.48, 0.14), 0.55, 0.85);
    m.push_box(Vec3::new(0.22, 0.48, 0.0), Vec3::new(0.14, 0.48, 0.14), 0.55, 0.85);
    // Brutalist torso slab
    m.push_box(Vec3::new(0.0, 1.24, 0.0), Vec3::new(0.42, 0.36, 0.24), 0.72, 1.0);
    // Angular shoulder armor
    m.push_box(Vec3::new(-0.54, 1.44, 0.0), Vec3::new(0.16, 0.18, 0.22), 0.75, 1.0);
    m.push_box(Vec3::new(0.54, 1.44, 0.0), Vec3::new(0.16, 0.18, 0.22), 0.75, 1.0);
    // Monolith visor head
    m.push_box(Vec3::new(0.0, 1.76, -0.02), Vec3::new(0.22, 0.18, 0.22), 0.82, 1.0);
    // Weapon arm
    m.push_box(Vec3::new(0.44, 1.18, -0.44), Vec3::new(0.08, 0.08, 0.36), 0.75, 0.95);
    m
}

pub fn gen_rubble_chunk_mesh(variant: u8) -> MeshData {
    let mut m = MeshData::new();
    let v = (variant as f32) * 0.12;
    m.push_box(Vec3::ZERO, Vec3::new(0.5, 0.36 + v * 0.2, 0.44), 0.6, 0.95);
    m.push_box(Vec3::new(0.18, 0.16, -0.10), Vec3::new(0.26, 0.22, 0.26), 0.7, 1.0);
    m
}
