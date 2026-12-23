pub mod geom;
pub mod mat;
pub mod palette;
pub mod quat;
pub mod rng;
pub mod vec;

pub use geom::{ray_sphere, Aabb, Capsule, Frustum, Plane, Ray, Transform};
pub use mat::{Mat3, Mat4};
pub use quat::Quat;
pub use rng::Rng;
pub use vec::{Vec2, Vec3, Vec4};

#[inline]
pub fn clamp(x: f32, lo: f32, hi: f32) -> f32 {
    x.max(lo).min(hi)
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = clamp((x - edge0) / (edge1 - edge0).max(1e-6), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn damp(current: f32, target: f32, lambda: f32, dt: f32) -> f32 {
    lerp(current, target, 1.0 - (-lambda * dt).exp())
}

#[inline]
pub fn damp_vec3(current: Vec3, target: Vec3, lambda: f32, dt: f32) -> Vec3 {
    let t = 1.0 - (-lambda * dt).exp();
    current.lerp(target, t)
}
