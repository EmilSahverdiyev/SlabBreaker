use crate::{Quat, Vec3};

#[derive(Copy, Clone, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub const fn new(min: Vec3, max: Vec3) -> Self {
        Self { min, max }
    }
    pub fn from_center_half(center: Vec3, half: Vec3) -> Self {
        Self { min: center - half, max: center + half }
    }
    pub fn center(self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
    pub fn half_extents(self) -> Vec3 {
        (self.max - self.min) * 0.5
    }
    pub fn size(self) -> Vec3 {
        self.max - self.min
    }
    pub fn intersects(self, o: Self) -> bool {
        self.min.x < o.max.x && self.max.x > o.min.x
            && self.min.y < o.max.y && self.max.y > o.min.y
            && self.min.z < o.max.z && self.max.z > o.min.z
    }
    pub fn contains(self, p: Vec3) -> bool {
        p.x >= self.min.x && p.x <= self.max.x
            && p.y >= self.min.y && p.y <= self.max.y
            && p.z >= self.min.z && p.z <= self.max.z
    }
    pub fn expand(self, margin: Vec3) -> Self {
        Self::new(self.min - margin, self.max + margin)
    }
    pub fn intersect_ray(self, ray: Ray, max_t: f32) -> Option<(f32, Vec3)> {
        let mut tmin = 0.0f32;
        let mut tmax = max_t;
        let mut normal = Vec3::ZERO;
        let axes = [
            (ray.origin.x, ray.dir.x, self.min.x, self.max.x, Vec3::X),
            (ray.origin.y, ray.dir.y, self.min.y, self.max.y, Vec3::Y),
            (ray.origin.z, ray.dir.z, self.min.z, self.max.z, Vec3::Z),
        ];
        for (orig, dir, bmin, bmax, axis) in axes {
            if dir.abs() < 1e-7 {
                if orig < bmin || orig > bmax {
                    return None;
                }
            } else {
                let inv = 1.0 / dir;
                let mut t1 = (bmin - orig) * inv;
                let mut t2 = (bmax - orig) * inv;
                let mut n = -axis;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                    n = axis;
                }
                if t1 > tmin {
                    tmin = t1;
                    normal = n;
                }
                tmax = tmax.min(t2);
                if tmin > tmax {
                    return None;
                }
            }
        }
        if tmin >= 0.0 && tmin <= max_t {
            Some((tmin, normal))
        } else {
            None
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

impl Ray {
    pub fn new(origin: Vec3, dir: Vec3) -> Self {
        Self { origin, dir: dir.normalized() }
    }
    pub fn at(self, t: f32) -> Vec3 {
        self.origin + self.dir * t
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Plane {
    pub normal: Vec3,
    pub d: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct Capsule {
    pub base: Vec3,
    pub height: f32,
    pub radius: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct Frustum {
    pub planes: [Plane; 6],
}

#[derive(Copy, Clone, Debug)]
pub struct Transform {
    pub pos: Vec3,
    pub rot: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self { pos: Vec3::ZERO, rot: Quat::IDENTITY, scale: Vec3::ONE }
    }
}

impl Transform {
    pub fn lerp(self, other: Self, alpha: f32) -> Self {
        Self {
            pos: self.pos.lerp(other.pos, alpha),
            rot: self.rot.nlerp(other.rot, alpha),
            scale: self.scale.lerp(other.scale, alpha),
        }
    }
}

/// Ray vs sphere helper (used for relays, enemies, bolts, molten cylinder).
pub fn ray_sphere(ray: Ray, center: Vec3, radius: f32, max_t: f32) -> Option<(f32, Vec3)> {
    let oc = ray.origin - center;
    let b = oc.dot(ray.dir);
    let c = oc.dot(oc) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let s = disc.sqrt();
    let mut t = -b - s;
    if t < 0.0 {
        t = -b + s;
    }
    if t >= 0.0 && t <= max_t {
        let p = ray.at(t);
        Some((t, (p - center).normalize_or(Vec3::Y)))
    } else {
        None
    }
}
