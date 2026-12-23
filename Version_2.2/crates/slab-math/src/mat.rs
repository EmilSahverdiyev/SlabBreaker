use crate::{Quat, Vec3, Vec4};

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Mat3 {
    pub cols: [Vec3; 3],
}

impl Mat3 {
    pub const IDENTITY: Self = Self {
        cols: [Vec3::X, Vec3::Y, Vec3::Z],
    };

    pub fn from_quat(q: Quat) -> Self {
        let (x, y, z, w) = (q.x, q.y, q.z, q.w);
        let (xx, yy, zz) = (x * x, y * y, z * z);
        let (xy, xz, yz) = (x * y, x * z, y * z);
        let (wx, wy, wz) = (w * x, w * y, w * z);
        Self {
            cols: [
                Vec3::new(1.0 - 2.0 * (yy + zz), 2.0 * (xy + wz), 2.0 * (xz - wy)),
                Vec3::new(2.0 * (xy - wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz + wx)),
                Vec3::new(2.0 * (xz + wy), 2.0 * (yz - wx), 1.0 - 2.0 * (xx + yy)),
            ],
        }
    }
}

/// Column-major 4x4 matrix matching OpenGL std140/GLSL layout.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Mat4 {
    pub cols: [Vec4; 4],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Self = Self {
        cols: [
            Vec4::new(1.0, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.0, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(0.0, 0.0, 0.0, 1.0),
        ],
    };

    pub fn to_cols_array(&self) -> [f32; 16] {
        [
            self.cols[0].x, self.cols[0].y, self.cols[0].z, self.cols[0].w,
            self.cols[1].x, self.cols[1].y, self.cols[1].z, self.cols[1].w,
            self.cols[2].x, self.cols[2].y, self.cols[2].z, self.cols[2].w,
            self.cols[3].x, self.cols[3].y, self.cols[3].z, self.cols[3].w,
        ]
    }

    pub fn from_translation(t: Vec3) -> Self {
        let mut m = Self::IDENTITY;
        m.cols[3] = Vec4::from_vec3(t, 1.0);
        m
    }

    pub fn from_scale(s: Vec3) -> Self {
        Self {
            cols: [
                Vec4::new(s.x, 0.0, 0.0, 0.0),
                Vec4::new(0.0, s.y, 0.0, 0.0),
                Vec4::new(0.0, 0.0, s.z, 0.0),
                Vec4::new(0.0, 0.0, 0.0, 1.0),
            ],
        }
    }

    pub fn from_trs(t: Vec3, r: Quat, s: Vec3) -> Self {
        let rot = Mat3::from_quat(r);
        Self {
            cols: [
                Vec4::from_vec3(rot.cols[0] * s.x, 0.0),
                Vec4::from_vec3(rot.cols[1] * s.y, 0.0),
                Vec4::from_vec3(rot.cols[2] * s.z, 0.0),
                Vec4::from_vec3(t, 1.0),
            ],
        }
    }

    pub fn mul(self, rhs: Self) -> Self {
        let mut cols = [Vec4::ZERO; 4];
        for c in 0..4 {
            let v = rhs.cols[c];
            cols[c] = self.cols[0] * v.x
                + self.cols[1] * v.y
                + self.cols[2] * v.z
                + self.cols[3] * v.w;
        }
        Self { cols }
    }

    pub fn mul_vec4(self, v: Vec4) -> Vec4 {
        self.cols[0] * v.x + self.cols[1] * v.y + self.cols[2] * v.z + self.cols[3] * v.w
    }

    pub fn mul_point(self, p: Vec3) -> Vec3 {
        let r = self.mul_vec4(Vec4::from_vec3(p, 1.0));
        if r.w.abs() > 1e-6 {
            r.xyz() * (1.0 / r.w)
        } else {
            r.xyz()
        }
    }

    pub fn perspective_rh(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov_y_rad * 0.5).tan();
        let nf = 1.0 / (near - far);
        Self {
            cols: [
                Vec4::new(f / aspect.max(0.01), 0.0, 0.0, 0.0),
                Vec4::new(0.0, f, 0.0, 0.0),
                Vec4::new(0.0, 0.0, (far + near) * nf, -1.0),
                Vec4::new(0.0, 0.0, (2.0 * far * near) * nf, 0.0),
            ],
        }
    }

    pub fn ortho_rh(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Self {
        let rl = 1.0 / (r - l);
        let tb = 1.0 / (t - b);
        let fn_ = 1.0 / (f - n);
        Self {
            cols: [
                Vec4::new(2.0 * rl, 0.0, 0.0, 0.0),
                Vec4::new(0.0, 2.0 * tb, 0.0, 0.0),
                Vec4::new(0.0, 0.0, -2.0 * fn_, 0.0),
                Vec4::new(-(r + l) * rl, -(t + b) * tb, -(f + n) * fn_, 1.0),
            ],
        }
    }

    pub fn look_at_rh(eye: Vec3, target: Vec3, up: Vec3) -> Self {
        let f = (target - eye).normalize_or(Vec3::new(0.0, 0.0, -1.0));
        let s = f.cross(up).normalize_or(Vec3::X);
        let u = s.cross(f);
        Self {
            cols: [
                Vec4::new(s.x, u.x, -f.x, 0.0),
                Vec4::new(s.y, u.y, -f.y, 0.0),
                Vec4::new(s.z, u.z, -f.z, 0.0),
                Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
            ],
        }
    }
}
