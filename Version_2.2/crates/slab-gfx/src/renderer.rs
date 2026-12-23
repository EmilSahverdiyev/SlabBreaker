use std::ffi::CStr;
use std::os::raw::c_void;
use std::path::Path;

use slab_assets::{
    gen_brute_enemy_rig, gen_chamfered_slab_mesh, gen_concrete_pack_tex, gen_console_desk_mesh,
    gen_core_relay_mesh, gen_drone_mesh, gen_lamp_fixture_mesh, gen_monitor_mesh, gen_player_rig,
    gen_rubble_chunk_mesh, gen_seraph_enemy_rig, gen_stalker_mesh, gen_stencil_font_atlas,
    gen_unit_cube_mesh, gen_weapon_pack_meshes, glyph_advance, measure_text_px, MeshData,
    RichMeshData, RichVertex, Vertex, FONT_COLS, FONT_ROWS,
};
use slab_math::{Mat4, Quat, Vec3};

use crate::gl33::*;
use crate::png;
use crate::shader::{bind_ubo, compile_program, uloc};

const MAX_POINT_LIGHTS: usize = 8;
const MAX_SLAB_INSTANCES: usize = 1024;
const MAX_VFX_INSTANCES: usize = 2048;
const MAX_HUD_VERTS: usize = 24_576;

/// Selectable graphics quality preset (Settings -> Graphics Preset: Low / Medium / High).
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum GraphicsPreset {
    Low,
    Medium,
    High,
}

impl GraphicsPreset {
    pub fn name(self) -> &'static str {
        match self {
            GraphicsPreset::Low => "LOW",
            GraphicsPreset::Medium => "MEDIUM",
            GraphicsPreset::High => "HIGH",
        }
    }

    pub fn cycle(self, delta: i32) -> Self {
        let idx = match self {
            GraphicsPreset::Low => 0,
            GraphicsPreset::Medium => 1,
            GraphicsPreset::High => 2,
        };
        match (idx + delta).rem_euclid(3) {
            0 => GraphicsPreset::Low,
            1 => GraphicsPreset::Medium,
            _ => GraphicsPreset::High,
        }
    }

    /// Shadow map resolution (`0` = shadows disabled on Low; `512` Medium; `1024` High).
    pub fn shadow_res(self) -> i32 {
        match self {
            GraphicsPreset::Low => 0,
            GraphicsPreset::Medium => 512,
            GraphicsPreset::High => 1024,
        }
    }

    /// Shader shadow PCF mode (`0` = off, `2` = 4-tap PCF, `3` = 9-tap PCF).
    pub fn shadow_mode(self) -> f32 {
        match self {
            GraphicsPreset::Low => 0.0,
            GraphicsPreset::Medium => 2.0,
            GraphicsPreset::High => 3.0,
        }
    }

    /// Concrete UV & bump mode (`0` = simple UV no bump, `1` = simple UV + bump, `2` = full triplanar + bump).
    pub fn triplanar_mode(self) -> f32 {
        match self {
            GraphicsPreset::Low => 0.0,
            GraphicsPreset::Medium => 1.0,
            GraphicsPreset::High => 2.0,
        }
    }

    /// Active dynamic point light cap (`4` Low, `4` Medium, `8` High).
    pub fn max_point_lights(self) -> usize {
        match self {
            GraphicsPreset::Low => 4,
            GraphicsPreset::Medium => 4,
            GraphicsPreset::High => 8,
        }
    }

    /// Bloom separable blur iterations (`0` = disabled on Low, `1` Medium, `2` High).
    pub fn bloom_passes(self) -> usize {
        match self {
            GraphicsPreset::Low => 0,
            GraphicsPreset::Medium => 1,
            GraphicsPreset::High => 2,
        }
    }

    /// Whether to allocate packed HDR `R11G11B10F` (`true` on Med/High) vs `RGBA8` (`false` on Low).
    pub fn use_hdr_r11g11b10f(self) -> bool {
        !matches!(self, GraphicsPreset::Low)
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct SlabInstance {
    pub model: Mat4,
    pub state: [f32; 4], // x=fracture, y=stress, z=hazard_band, w=uv_scale
    pub tint: [f32; 4],  // rgb=concrete linear tint, a=roughness_bias
    pub tri_offset: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct PointLight {
    pub pos_inv_rad_sq: [f32; 4],
    pub color_intensity: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct FrameUniforms {
    view_proj: Mat4,
    light_vp: Mat4,
    cam_pos: [f32; 4],
    sun_dir_time: [f32; 4],
    fog_params: [f32; 4],
    fx_params: [f32; 4], // x=bullet_time, y=shaft_floor_y, z=shadow_bias, w=exposure
}

#[repr(C)]
#[derive(Copy, Clone)]
struct LightUniforms {
    pos_rad: [[f32; 4]; MAX_POINT_LIGHTS],
    col_int: [[f32; 4]; MAX_POINT_LIGHTS],
    count: [i32; 4],
}

pub struct FrameView {
    pub cam_pos: Vec3,
    pub cam_fwd: Vec3,
    pub view_proj: Mat4,
    pub sun_dir: Vec3,
    pub elapsed_s: f32,
    pub bullet_time: f32,
    pub shaft_floor_y: f32,
    pub exposure: f32,
    pub hit_flash: f32,
    pub arena_radius: f32,
    pub skip_shadows: bool,
    pub menu_mode: bool,
}

/// Complete animation state for the 14-part articulated hybrid Player Unit ("Breacher Exo-Droid").
#[derive(Copy, Clone, Debug)]
pub struct PlayerAnimPose {
    pub pos: Vec3,
    pub yaw: f32,
    pub aim_pitch: f32,
    pub scale: Vec3,
    pub move_speed: f32,
    pub strafe_right: f32,
    pub stride_phase: f32,
    pub grounded: bool,
    pub vel_y: f32,
    pub sliding: bool,
    pub slamming: bool,
    pub slam_impact: f32,
    pub parry_t: f32,        // 0..1 (1 -> 0) parry gauntlet sweep
    pub parry_success: f32,  // 0..1 bright cyan surge on successful parry
    pub kick_t: f32,         // 0..1 hydraulic leg kick thrust
    pub fire_recoil: f32,    // 0..1 revolver recoil
    pub reload_p: f32,       // 0..1 reload progress (0 -> 1 barrel break + drum swap!)
    pub cyl_angle: f32,
    pub heat: f32,
    pub flash: f32,
    pub tint: Vec3,
    pub explode: f32,        // 0.0 normal, >0.0 in Debug Lab exploded-joints mode
}

impl Default for PlayerAnimPose {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            yaw: 0.0,
            aim_pitch: 0.0,
            scale: Vec3::ONE,
            move_speed: 0.0,
            strafe_right: 0.0,
            stride_phase: 0.0,
            grounded: true,
            vel_y: 0.0,
            sliding: false,
            slamming: false,
            slam_impact: 0.0,
            parry_t: 0.0,
            parry_success: 0.0,
            kick_t: 0.0,
            fire_recoil: 0.0,
            reload_p: 0.0,
            cyl_angle: 0.0,
            heat: 0.0,
            flash: 0.0,
            tint: Vec3::ONE,
            explode: 0.0,
        }
    }
}

/// Complete animation state for the upgraded 9-part Enemy 1 (Stalker Brute / Monolith Warlord).
#[derive(Copy, Clone, Debug)]
pub struct BruteAnimPose {
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: Vec3,
    pub stride_phase: f32,
    pub move_frac: f32,
    pub aim_pitch: f32,
    pub fire_recoil: f32,
    pub cannon_roll: f32,
    pub charge: f32,
    pub kick_windup: f32, // 0..0.34s leg cocked back
    pub kick_active: f32, // 0..0.24s explosive snap kick!
    pub stun_t: f32,      // >0 staggered after being parried
    pub flinch_t: f32,    // 0..1 hit-recoil snap
    pub flash: f32,
    pub tint: Vec3,
    pub explode: f32,
}

impl Default for BruteAnimPose {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            yaw: 0.0,
            scale: Vec3::ONE,
            stride_phase: 0.0,
            move_frac: 0.0,
            aim_pitch: 0.0,
            fire_recoil: 0.0,
            cannon_roll: 0.0,
            charge: 0.0,
            kick_windup: 0.0,
            kick_active: 0.0,
            stun_t: 0.0,
            flinch_t: 0.0,
            flash: 0.0,
            tint: Vec3::ONE,
            explode: 0.0,
        }
    }
}

/// Complete animation state for the upgraded 8-part Enemy 2 (Gilded-Obsidian Seraph Drone).
#[derive(Copy, Clone, Debug)]
pub struct SeraphAnimPose {
    pub pos: Vec3,
    pub yaw: f32,
    pub aim_pitch: f32,
    pub scale: Vec3,
    pub wing_phase: f32,
    pub bank_roll: f32,
    pub dive_sweep: f32,
    pub charge: f32,
    pub fire_recoil: f32,
    pub flinch_t: f32,
    pub flash: f32,
    pub tint: Vec3,
    pub explode: f32,
}

impl Default for SeraphAnimPose {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            yaw: 0.0,
            aim_pitch: 0.0,
            scale: Vec3::ONE,
            wing_phase: 0.0,
            bank_roll: 0.0,
            dive_sweep: 0.0,
            charge: 0.0,
            fire_recoil: 0.0,
            flinch_t: 0.0,
            flash: 0.0,
            tint: Vec3::ONE,
            explode: 0.0,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct PostParams {
    pub elapsed_s: f32,
    pub exposure: f32,
    pub bloom_strength: f32,
    pub chromatic_aberration: f32,
    pub vignette: f32,
    pub film_grain: f32,
    pub scanlines: f32,
    pub bullet_time: f32,
    pub hurt_flash: f32,
    pub menu_optics: f32, // 1.0 on menus (extra prismatic overhead halo + moody grading), 0.0 in gameplay
}

impl Default for PostParams {
    fn default() -> Self {
        Self {
            elapsed_s: 0.0,
            exposure: 1.04,
            bloom_strength: 0.52,
            chromatic_aberration: 0.35,
            vignette: 0.42,
            film_grain: 0.032,
            scanlines: 0.06,
            bullet_time: 0.0,
            hurt_flash: 0.0,
            menu_optics: 0.0,
        }
    }
}

#[derive(Copy, Clone)]
pub struct ColorMeshDraw {
    pub model: Mat4,
    pub color: Vec3,
    pub emissive: Vec3,
    pub metallic: f32,
}

#[derive(Copy, Clone)]
pub struct VfxBox {
    pub pos: Vec3,
    pub rot: Quat,
    pub scale: Vec3,
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct VfxInstance {
    model: Mat4,
    color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct HudVert {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    sdf: [f32; 2], // x = weight (0.0 for solid rect, >0.0 for SDF glyph), y = glow
}

struct GpuMesh {
    vao: u32,
    vbo: u32,
    ebo: u32,
    index_count: i32,
}

struct GpuRichMesh {
    vao: u32,
    index_count: i32,
}

struct GpuPlayerRig {
    pelvis: GpuRichMesh,
    torso: GpuRichMesh,
    head: GpuRichMesh,
    left_upper_arm: GpuRichMesh,
    left_forearm_gauntlet: GpuRichMesh,
    right_upper_arm: GpuRichMesh,
    right_forearm_hand: GpuRichMesh,
    left_thigh: GpuRichMesh,
    left_shin_boot: GpuRichMesh,
    right_thigh: GpuRichMesh,
    right_shin_boot: GpuRichMesh,
    revolver_receiver: GpuRichMesh,
    revolver_barrel: GpuRichMesh,
    revolver_cylinder: GpuRichMesh,
    total_tris: usize,
    revolver_tris: usize,
}

struct GpuBruteRig {
    pelvis: GpuRichMesh,
    torso: GpuRichMesh,
    head: GpuRichMesh,
    right_arm_cannon: GpuRichMesh,
    left_arm: GpuRichMesh,
    left_thigh: GpuRichMesh,
    left_shin_boot: GpuRichMesh,
    right_thigh: GpuRichMesh,
    right_shin_boot: GpuRichMesh,
    total_tris: usize,
}

struct GpuSeraphRig {
    head: GpuRichMesh,
    torso: GpuRichMesh,
    tail_upper: GpuRichMesh,
    tail_lower: GpuRichMesh,
    left_wing_inner: GpuRichMesh,
    right_wing_inner: GpuRichMesh,
    left_wing_outer: GpuRichMesh,
    right_wing_outer: GpuRichMesh,
    total_tris: usize,
}

struct GpuWeaponPack {
    deagle_frame: GpuRichMesh,
    deagle_slide: GpuRichMesh,
    deagle_mag: GpuRichMesh,
    scythe: GpuRichMesh,
    boomerang: GpuRichMesh,
    gear_pickup: GpuRichMesh,
    deagle_tris: usize,
    scythe_tris: usize,
    boomerang_tris: usize,
}

struct PostTargets {
    scene_fbo: u32,
    scene_tex: u32,
    scene_depth_rb: u32,
    bloom_fbo: [u32; 2],
    bloom_tex: [u32; 2],
    bloom_w: u32,
    bloom_h: u32,
    format_name: &'static str,
}

fn create_post_targets(gl: &Gl33, w: u32, h: u32, preset: GraphicsPreset) -> PostTargets {
    let want_hdr = preset.use_hdr_r11g11b10f();
    let want_bloom = preset.bloom_passes() > 0;
    let bw = if want_bloom { (w / 4).max(1) } else { 2 };
    let bh = if want_bloom { (h / 4).max(1) } else { 2 };
    unsafe {
        let mut scene_fbo = 0;
        let mut scene_tex = 0;
        let mut scene_depth_rb = 0;
        (gl.glGenFramebuffers)(1, &mut scene_fbo);
        glGenTextures(1, &mut scene_tex);
        (gl.glGenRenderbuffers)(1, &mut scene_depth_rb);

        (gl.glBindFramebuffer)(GL_FRAMEBUFFER, scene_fbo);
        glBindTexture(GL_TEXTURE_2D, scene_tex);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);

        (gl.glBindRenderbuffer)(GL_RENDERBUFFER, scene_depth_rb);
        (gl.glRenderbufferStorage)(GL_RENDERBUFFER, GL_DEPTH_COMPONENT24, w as i32, h as i32);
        (gl.glFramebufferRenderbuffer)(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, scene_depth_rb);

        // Select packed HDR R11G11B10F on Medium/High (fallback RGBA16F -> RGBA8), or lightweight RGBA8 on Low!
        let (color_ifmt, color_fmt, color_ty, format_name) = if want_hdr {
            glTexImage2D(
                GL_TEXTURE_2D, 0, GL_R11F_G11F_B10F as i32, w as i32, h as i32, 0,
                GL_RGB, GL_UNSIGNED_INT_10F_11F_11F_REV, std::ptr::null(),
            );
            (gl.glFramebufferTexture2D)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, scene_tex, 0);
            if (gl.glCheckFramebufferStatus)(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE {
                (GL_R11F_G11F_B10F as i32, GL_RGB, GL_UNSIGNED_INT_10F_11F_11F_REV, "R11G11B10F")
            } else {
                glTexImage2D(
                    GL_TEXTURE_2D, 0, GL_RGBA16F as i32, w as i32, h as i32, 0,
                    GL_RGBA, GL_HALF_FLOAT, std::ptr::null(),
                );
                (gl.glFramebufferTexture2D)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, scene_tex, 0);
                if (gl.glCheckFramebufferStatus)(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE {
                    (GL_RGBA16F as i32, GL_RGBA, GL_HALF_FLOAT, "RGBA16F")
                } else {
                    glTexImage2D(
                        GL_TEXTURE_2D, 0, GL_RGBA8 as i32, w as i32, h as i32, 0,
                        GL_RGBA, GL_UNSIGNED_BYTE, std::ptr::null(),
                    );
                    (gl.glFramebufferTexture2D)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, scene_tex, 0);
                    (GL_RGBA8 as i32, GL_RGBA, GL_UNSIGNED_BYTE, "RGBA8")
                }
            }
        } else {
            glTexImage2D(
                GL_TEXTURE_2D, 0, GL_RGBA8 as i32, w as i32, h as i32, 0,
                GL_RGBA, GL_UNSIGNED_BYTE, std::ptr::null(),
            );
            (gl.glFramebufferTexture2D)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, scene_tex, 0);
            (GL_RGBA8 as i32, GL_RGBA, GL_UNSIGNED_BYTE, "RGBA8")
        };

        let mut bloom_fbo = [0u32; 2];
        let mut bloom_tex = [0u32; 2];
        (gl.glGenFramebuffers)(2, bloom_fbo.as_mut_ptr());
        glGenTextures(2, bloom_tex.as_mut_ptr());
        let zero_px = [0u8; 16]; // 2x2 black RGBA8 when bloom disabled
        for i in 0..2 {
            (gl.glBindFramebuffer)(GL_FRAMEBUFFER, bloom_fbo[i]);
            glBindTexture(GL_TEXTURE_2D, bloom_tex[i]);
            if want_bloom {
                glTexImage2D(GL_TEXTURE_2D, 0, color_ifmt, bw as i32, bh as i32, 0, color_fmt, color_ty, std::ptr::null());
            } else {
                glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8 as i32, 2, 2, 0, GL_RGBA, GL_UNSIGNED_BYTE, zero_px.as_ptr() as *const c_void);
            }
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
            (gl.glFramebufferTexture2D)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, bloom_tex[i], 0);
        }
        (gl.glBindFramebuffer)(GL_FRAMEBUFFER, 0);

        PostTargets {
            scene_fbo,
            scene_tex,
            scene_depth_rb,
            bloom_fbo,
            bloom_tex,
            bloom_w: bw,
            bloom_h: bh,
            format_name,
        }
    }
}

fn create_shadow_target(gl: &Gl33, res: i32) -> (u32, u32) {
    let r = res.max(16);
    unsafe {
        let mut shadow_fbo = 0;
        let mut shadow_tex = 0;
        glGenTextures(1, &mut shadow_tex);
        glBindTexture(GL_TEXTURE_2D, shadow_tex);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_DEPTH_COMPONENT24 as i32, r, r, 0, GL_DEPTH_COMPONENT, GL_UNSIGNED_INT, std::ptr::null());
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_BORDER);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_BORDER);
        let border = [1.0f32, 1.0, 1.0, 1.0];
        glTexParameterfv(GL_TEXTURE_2D, GL_TEXTURE_BORDER_COLOR, border.as_ptr());
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_COMPARE_MODE, GL_COMPARE_REF_TO_TEXTURE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_COMPARE_FUNC, GL_LEQUAL);

        (gl.glGenFramebuffers)(1, &mut shadow_fbo);
        (gl.glBindFramebuffer)(GL_FRAMEBUFFER, shadow_fbo);
        (gl.glFramebufferTexture2D)(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_TEXTURE_2D, shadow_tex, 0);
        glDrawBuffer(GL_NONE);
        glReadBuffer(GL_NONE);
        let fb_status = (gl.glCheckFramebufferStatus)(GL_FRAMEBUFFER);
        if fb_status != GL_FRAMEBUFFER_COMPLETE {
            eprintln!("[GL WARN] Shadow FBO ({r}x{r}) incomplete: 0x{fb_status:X}");
        }
        (gl.glBindFramebuffer)(GL_FRAMEBUFFER, 0);
        (shadow_fbo, shadow_tex)
    }
}

fn destroy_post_targets(gl: &Gl33, t: &PostTargets) {
    unsafe {
        (gl.glDeleteFramebuffers)(1, &t.scene_fbo);
        (gl.glDeleteFramebuffers)(2, t.bloom_fbo.as_ptr());
        glDeleteTextures(1, &t.scene_tex);
        glDeleteTextures(2, t.bloom_tex.as_ptr());
        (gl.glDeleteRenderbuffers)(1, &t.scene_depth_rb);
    }
}

fn upload_mesh(gl: &Gl33, data: &MeshData) -> GpuMesh {
    unsafe {
        let mut vao = 0;
        let mut vbo = 0;
        let mut ebo = 0;
        (gl.glGenVertexArrays)(1, &mut vao);
        (gl.glGenBuffers)(1, &mut vbo);
        (gl.glGenBuffers)(1, &mut ebo);
        (gl.glBindVertexArray)(vao);

        (gl.glBindBuffer)(GL_ARRAY_BUFFER, vbo);
        (gl.glBufferData)(
            GL_ARRAY_BUFFER,
            (data.vertices.len() * std::mem::size_of::<Vertex>()) as isize,
            data.vertices.as_ptr() as *const c_void,
            GL_STATIC_DRAW,
        );
        (gl.glBindBuffer)(GL_ELEMENT_ARRAY_BUFFER, ebo);
        (gl.glBufferData)(
            GL_ELEMENT_ARRAY_BUFFER,
            (data.indices.len() * std::mem::size_of::<u16>()) as isize,
            data.indices.as_ptr() as *const c_void,
            GL_STATIC_DRAW,
        );

        let stride = std::mem::size_of::<Vertex>() as i32;
        (gl.glEnableVertexAttribArray)(0);
        (gl.glVertexAttribPointer)(0, 3, GL_FLOAT, GL_FALSE, stride, 0 as *const c_void);
        (gl.glEnableVertexAttribArray)(1);
        (gl.glVertexAttribPointer)(1, 3, GL_FLOAT, GL_FALSE, stride, 12 as *const c_void);
        (gl.glEnableVertexAttribArray)(2);
        (gl.glVertexAttribPointer)(2, 1, GL_FLOAT, GL_FALSE, stride, 24 as *const c_void);
        (gl.glBindVertexArray)(0);
        GpuMesh { vao, vbo, ebo, index_count: data.indices.len() as i32 }
    }
}

fn upload_rich_mesh(gl: &Gl33, data: &RichMeshData) -> GpuRichMesh {
    unsafe {
        let mut vao = 0;
        let mut vbo = 0;
        let mut ebo = 0;
        (gl.glGenVertexArrays)(1, &mut vao);
        (gl.glGenBuffers)(1, &mut vbo);
        (gl.glGenBuffers)(1, &mut ebo);
        (gl.glBindVertexArray)(vao);

        (gl.glBindBuffer)(GL_ARRAY_BUFFER, vbo);
        (gl.glBufferData)(
            GL_ARRAY_BUFFER,
            (data.vertices.len() * std::mem::size_of::<RichVertex>()) as isize,
            data.vertices.as_ptr() as *const c_void,
            GL_STATIC_DRAW,
        );
        (gl.glBindBuffer)(GL_ELEMENT_ARRAY_BUFFER, ebo);
        (gl.glBufferData)(
            GL_ELEMENT_ARRAY_BUFFER,
            (data.indices.len() * std::mem::size_of::<u32>()) as isize,
            data.indices.as_ptr() as *const c_void,
            GL_STATIC_DRAW,
        );

        let stride = std::mem::size_of::<RichVertex>() as i32;
        // 0: pos [f32;3] @ 0
        (gl.glEnableVertexAttribArray)(0);
        (gl.glVertexAttribPointer)(0, 3, GL_FLOAT, GL_FALSE, stride, 0 as *const c_void);
        // 1: normal [f32;3] @ 12
        (gl.glEnableVertexAttribArray)(1);
        (gl.glVertexAttribPointer)(1, 3, GL_FLOAT, GL_FALSE, stride, 12 as *const c_void);
        // 2: ao f32 @ 24
        (gl.glEnableVertexAttribArray)(2);
        (gl.glVertexAttribPointer)(2, 1, GL_FLOAT, GL_FALSE, stride, 24 as *const c_void);
        // 3: color [f32;3] @ 28
        (gl.glEnableVertexAttribArray)(3);
        (gl.glVertexAttribPointer)(3, 3, GL_FLOAT, GL_FALSE, stride, 28 as *const c_void);
        // 4: emissive [f32;3] @ 40
        (gl.glEnableVertexAttribArray)(4);
        (gl.glVertexAttribPointer)(4, 3, GL_FLOAT, GL_FALSE, stride, 40 as *const c_void);
        // 5: metallic f32 @ 52
        (gl.glEnableVertexAttribArray)(5);
        (gl.glVertexAttribPointer)(5, 1, GL_FLOAT, GL_FALSE, stride, 52 as *const c_void);
        (gl.glBindVertexArray)(0);
        GpuRichMesh { vao, index_count: data.indices.len() as i32 }
    }
}

pub struct Renderer {
    gl: Gl33,
    w: u32,
    h: u32,
    preset: GraphicsPreset,
    shadow_res: i32,

    prog_sky: u32,
    prog_shadow: u32,
    prog_slab: u32,
    prog_entity: u32,
    prog_rich_entity: u32,
    prog_vfx: u32,
    prog_bloom_extract: u32,
    prog_bloom_blur: u32,
    prog_post: u32,
    prog_hud: u32,

    ubo_frame: u32,
    ubo_light: u32,

    shadow_fbo: u32,
    shadow_tex: u32,
    post: PostTargets,
    concrete_tex: u32,
    font_tex: u32,

    slab_mesh: GpuMesh,
    slab_inst_vbo: u32,
    cube_mesh: GpuMesh,
    vfx_vao: u32,
    vfx_inst_vbo: u32,
    vfx_insts: Vec<VfxInstance>,
    relay_mesh: GpuMesh,
    drone_mesh: GpuMesh,
    stalker_mesh: GpuMesh,
    player_rig: GpuPlayerRig,
    brute_rig: GpuBruteRig,
    seraph_rig: GpuSeraphRig,
    weapons: GpuWeaponPack,
    rubble_mesh: GpuMesh,
    console_mesh: GpuMesh,
    monitor_mesh: GpuMesh,
    lamp_mesh: GpuMesh,
    sky_vao: u32,

    hud_vao: u32,
    hud_vbo: u32,
    hud_verts: Vec<HudVert>,
    present_buf: Vec<u8>,
    present_pbos: [u32; 2],
    pbo_w: u32,
    pbo_h: u32,
    pbo_idx: usize,
    pbo_primed: bool,

    // Cached uniform locations
    u_slab_shadow_texel: i32,
    u_slab_quality: i32,
    u_ent_model: i32,
    u_ent_color: i32,
    u_ent_emissive: i32,
    u_ent_metallic: i32,
    u_rich_model: i32,
    u_rich_tint: i32,
    u_rich_flash: i32,
    u_rich_em_boost: i32,
    u_sky_inv_vp: i32,
    u_sky_sun: i32,
    u_sky_bt: i32,
    u_sky_time: i32,
    u_blur_dir: i32,
    u_post_params0: i32, // x=exposure, y=bloom, z=ca, w=vignette
    u_post_params1: i32, // x=grain, y=scanlines, z=time, w=menu_optics
    u_post_params2: i32, // x=bullet_time, y=hurt_flash, z=aspect, w=0
    u_hud_screen: i32,

    light_vp: Mat4,
    elapsed_s: f32,
    pub gpu_name: String,
    pub last_hud_draws: u32,
    pub last_vfx_draws: u32,
}

impl Renderer {
    pub fn new(w: u32, h: u32) -> Result<Self, String> {
        let gl = Gl33::load()?;
        let gpu_name = unsafe {
            let p = glGetString(GL_RENDERER);
            let v = glGetString(GL_VERSION);
            let r_s = if p.is_null() { "OpenGL" } else { CStr::from_ptr(p as *const i8).to_str().unwrap_or("OpenGL") };
            let v_s = if v.is_null() { "?" } else { CStr::from_ptr(v as *const i8).to_str().unwrap_or("?") };
            format!("{r_s} ({v_s})")
        };

        let slab_attribs: &[(u32, &str)] = &[
            (0, "a_pos"),
            (1, "a_normal"),
            (2, "a_ao"),
            (3, "a_model"),
            (7, "a_slab_state"),
            (8, "a_albedo_tint"),
            (9, "a_tri_offset"),
        ];
        let ent_attribs: &[(u32, &str)] = &[(0, "a_pos"), (1, "a_normal"), (2, "a_ao")];
        let rich_attribs: &[(u32, &str)] = &[
            (0, "a_pos"),
            (1, "a_normal"),
            (2, "a_ao"),
            (3, "a_color"),
            (4, "a_emissive"),
            (5, "a_metallic"),
        ];
        let vfx_attribs: &[(u32, &str)] = &[(0, "a_pos"), (1, "a_model"), (5, "a_color")];
        let hud_attribs: &[(u32, &str)] = &[(0, "a_pos"), (1, "a_uv"), (2, "a_color"), (3, "a_sdf")];

        let prog_sky = compile_program(&gl, FULLSCREEN_VERT, SKY_FRAG, &[], "sky")?;
        let prog_shadow = compile_program(&gl, SHADOW_VERT, SHADOW_FRAG, slab_attribs, "shadow")?;
        let prog_slab = compile_program(&gl, SLAB_VERT, SLAB_FRAG, slab_attribs, "slab")?;
        let prog_entity = compile_program(&gl, ENTITY_VERT, ENTITY_FRAG, ent_attribs, "entity")?;
        let prog_rich_entity = compile_program(&gl, RICH_ENTITY_VERT, RICH_ENTITY_FRAG, rich_attribs, "rich_entity")?;
        let prog_vfx = compile_program(&gl, VFX_VERT, VFX_FRAG, vfx_attribs, "vfx")?;
        let prog_bloom_extract = compile_program(&gl, FULLSCREEN_VERT, BLOOM_EXTRACT_FRAG, &[], "bloom_extract")?;
        let prog_bloom_blur = compile_program(&gl, FULLSCREEN_VERT, BLOOM_BLUR_FRAG, &[], "bloom_blur")?;
        let prog_post = compile_program(&gl, FULLSCREEN_VERT, POST_FRAG, &[], "post")?;
        let prog_hud = compile_program(&gl, HUD_VERT, HUD_FRAG, hud_attribs, "hud")?;

        bind_ubo(&gl, prog_shadow, "FrameUniforms", 0);
        bind_ubo(&gl, prog_slab, "FrameUniforms", 0);
        bind_ubo(&gl, prog_slab, "LightUniforms", 1);
        bind_ubo(&gl, prog_entity, "FrameUniforms", 0);
        bind_ubo(&gl, prog_entity, "LightUniforms", 1);
        bind_ubo(&gl, prog_rich_entity, "FrameUniforms", 0);
        bind_ubo(&gl, prog_rich_entity, "LightUniforms", 1);
        bind_ubo(&gl, prog_vfx, "FrameUniforms", 0);

        let mut ubo_frame = 0;
        let mut ubo_light = 0;
        unsafe {
            (gl.glGenBuffers)(1, &mut ubo_frame);
            (gl.glBindBuffer)(GL_UNIFORM_BUFFER, ubo_frame);
            (gl.glBufferData)(GL_UNIFORM_BUFFER, std::mem::size_of::<FrameUniforms>() as isize, std::ptr::null(), GL_STREAM_DRAW);
            (gl.glBindBufferBase)(GL_UNIFORM_BUFFER, 0, ubo_frame);

            (gl.glGenBuffers)(1, &mut ubo_light);
            (gl.glBindBuffer)(GL_UNIFORM_BUFFER, ubo_light);
            (gl.glBufferData)(GL_UNIFORM_BUFFER, std::mem::size_of::<LightUniforms>() as isize, std::ptr::null(), GL_STREAM_DRAW);
            (gl.glBindBufferBase)(GL_UNIFORM_BUFFER, 1, ubo_light);
        }

        let preset = GraphicsPreset::High;
        let shadow_res = preset.shadow_res().max(512);
        let (shadow_fbo, shadow_tex) = create_shadow_target(&gl, shadow_res);
        let post = create_post_targets(&gl, w.max(1), h.max(1), preset);

        // Procedural packed concrete texture (512x512 RGBA8)
        let pack = gen_concrete_pack_tex(512, 0x2026_1223_51AB);
        let mut concrete_tex = 0;
        unsafe {
            glGenTextures(1, &mut concrete_tex);
            glBindTexture(GL_TEXTURE_2D, concrete_tex);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8 as i32, pack.width as i32, pack.height as i32, 0, GL_RGBA, GL_UNSIGNED_BYTE, pack.pixels.as_ptr() as *const c_void);
            (gl.glGenerateMipmap)(GL_TEXTURE_2D);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        }

        // High-resolution SDF Geometric Sans font atlas (768x384 RGBA8, GL_LINEAR for silky SDF!)
        let font = gen_stencil_font_atlas();
        let mut font_tex = 0;
        unsafe {
            glGenTextures(1, &mut font_tex);
            glBindTexture(GL_TEXTURE_2D, font_tex);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8 as i32, font.width as i32, font.height as i32, 0, GL_RGBA, GL_UNSIGNED_BYTE, font.pixels.as_ptr() as *const c_void);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        }

        // Instanced brutalist slab mesh + instance VBO
        let slab_mesh = upload_mesh(&gl, &gen_chamfered_slab_mesh(0.028));
        let mut slab_inst_vbo = 0;
        unsafe {
            (gl.glBindVertexArray)(slab_mesh.vao);
            (gl.glGenBuffers)(1, &mut slab_inst_vbo);
            (gl.glBindBuffer)(GL_ARRAY_BUFFER, slab_inst_vbo);
            (gl.glBufferData)(GL_ARRAY_BUFFER, (MAX_SLAB_INSTANCES * std::mem::size_of::<SlabInstance>()) as isize, std::ptr::null(), GL_DYNAMIC_DRAW);
            let st = std::mem::size_of::<SlabInstance>() as i32;
            for col in 0..4u32 {
                let loc = 3 + col;
                (gl.glEnableVertexAttribArray)(loc);
                (gl.glVertexAttribPointer)(loc, 4, GL_FLOAT, GL_FALSE, st, (col as usize * 16) as *const c_void);
                (gl.glVertexAttribDivisor)(loc, 1);
            }
            (gl.glEnableVertexAttribArray)(7);
            (gl.glVertexAttribPointer)(7, 4, GL_FLOAT, GL_FALSE, st, 64 as *const c_void);
            (gl.glVertexAttribDivisor)(7, 1);
            (gl.glEnableVertexAttribArray)(8);
            (gl.glVertexAttribPointer)(8, 4, GL_FLOAT, GL_FALSE, st, 80 as *const c_void);
            (gl.glVertexAttribDivisor)(8, 1);
            (gl.glEnableVertexAttribArray)(9);
            (gl.glVertexAttribPointer)(9, 4, GL_FLOAT, GL_FALSE, st, 96 as *const c_void);
            (gl.glVertexAttribDivisor)(9, 1);
            (gl.glBindVertexArray)(0);
        }

        let cube_mesh = upload_mesh(&gl, &gen_unit_cube_mesh());
        // Instanced VFX box VAO + persistent instance VBO (1 normal + 1 additive draw call per frame!)
        let mut vfx_vao = 0;
        let mut vfx_inst_vbo = 0;
        unsafe {
            (gl.glGenVertexArrays)(1, &mut vfx_vao);
            (gl.glBindVertexArray)(vfx_vao);
            (gl.glBindBuffer)(GL_ARRAY_BUFFER, cube_mesh.vbo);
            (gl.glBindBuffer)(GL_ELEMENT_ARRAY_BUFFER, cube_mesh.ebo);
            let v_stride = std::mem::size_of::<Vertex>() as i32;
            (gl.glEnableVertexAttribArray)(0);
            (gl.glVertexAttribPointer)(0, 3, GL_FLOAT, GL_FALSE, v_stride, 0 as *const c_void);

            (gl.glGenBuffers)(1, &mut vfx_inst_vbo);
            (gl.glBindBuffer)(GL_ARRAY_BUFFER, vfx_inst_vbo);
            (gl.glBufferData)(
                GL_ARRAY_BUFFER,
                (MAX_VFX_INSTANCES * std::mem::size_of::<VfxInstance>()) as isize,
                std::ptr::null(),
                GL_DYNAMIC_DRAW,
            );
            let iv_st = std::mem::size_of::<VfxInstance>() as i32;
            for col in 0..4u32 {
                let loc = 1 + col;
                (gl.glEnableVertexAttribArray)(loc);
                (gl.glVertexAttribPointer)(loc, 4, GL_FLOAT, GL_FALSE, iv_st, (col as usize * 16) as *const c_void);
                (gl.glVertexAttribDivisor)(loc, 1);
            }
            (gl.glEnableVertexAttribArray)(5);
            (gl.glVertexAttribPointer)(5, 4, GL_FLOAT, GL_FALSE, iv_st, 64 as *const c_void);
            (gl.glVertexAttribDivisor)(5, 1);
            (gl.glBindVertexArray)(0);
        }
        let relay_mesh = upload_mesh(&gl, &gen_core_relay_mesh());
        let drone_mesh = upload_mesh(&gl, &gen_drone_mesh());
        let stalker_mesh = upload_mesh(&gl, &gen_stalker_mesh());
        let player_data = gen_player_rig();
        let p_rev_tris = (player_data.revolver_receiver.indices.len()
            + player_data.revolver_barrel.indices.len()
            + player_data.revolver_cylinder.indices.len()) / 3;
        let p_total_tris = (player_data.pelvis.indices.len()
            + player_data.torso.indices.len()
            + player_data.head.indices.len()
            + player_data.left_upper_arm.indices.len()
            + player_data.left_forearm_gauntlet.indices.len()
            + player_data.right_upper_arm.indices.len()
            + player_data.right_forearm_hand.indices.len()
            + player_data.left_thigh.indices.len()
            + player_data.left_shin_boot.indices.len()
            + player_data.right_thigh.indices.len()
            + player_data.right_shin_boot.indices.len()) / 3 + p_rev_tris;
        let player_rig = GpuPlayerRig {
            pelvis: upload_rich_mesh(&gl, &player_data.pelvis),
            torso: upload_rich_mesh(&gl, &player_data.torso),
            head: upload_rich_mesh(&gl, &player_data.head),
            left_upper_arm: upload_rich_mesh(&gl, &player_data.left_upper_arm),
            left_forearm_gauntlet: upload_rich_mesh(&gl, &player_data.left_forearm_gauntlet),
            right_upper_arm: upload_rich_mesh(&gl, &player_data.right_upper_arm),
            right_forearm_hand: upload_rich_mesh(&gl, &player_data.right_forearm_hand),
            left_thigh: upload_rich_mesh(&gl, &player_data.left_thigh),
            left_shin_boot: upload_rich_mesh(&gl, &player_data.left_shin_boot),
            right_thigh: upload_rich_mesh(&gl, &player_data.right_thigh),
            right_shin_boot: upload_rich_mesh(&gl, &player_data.right_shin_boot),
            revolver_receiver: upload_rich_mesh(&gl, &player_data.revolver_receiver),
            revolver_barrel: upload_rich_mesh(&gl, &player_data.revolver_barrel),
            revolver_cylinder: upload_rich_mesh(&gl, &player_data.revolver_cylinder),
            total_tris: p_total_tris,
            revolver_tris: p_rev_tris + (player_data.left_forearm_gauntlet.indices.len() / 3),
        };
        let brute_data = gen_brute_enemy_rig();
        let b_tris = (brute_data.pelvis.indices.len()
            + brute_data.torso.indices.len()
            + brute_data.head.indices.len()
            + brute_data.right_arm_cannon.indices.len()
            + brute_data.left_arm.indices.len()
            + brute_data.left_thigh.indices.len()
            + brute_data.left_shin_boot.indices.len()
            + brute_data.right_thigh.indices.len()
            + brute_data.right_shin_boot.indices.len()) / 3;
        let brute_rig = GpuBruteRig {
            pelvis: upload_rich_mesh(&gl, &brute_data.pelvis),
            torso: upload_rich_mesh(&gl, &brute_data.torso),
            head: upload_rich_mesh(&gl, &brute_data.head),
            right_arm_cannon: upload_rich_mesh(&gl, &brute_data.right_arm_cannon),
            left_arm: upload_rich_mesh(&gl, &brute_data.left_arm),
            left_thigh: upload_rich_mesh(&gl, &brute_data.left_thigh),
            left_shin_boot: upload_rich_mesh(&gl, &brute_data.left_shin_boot),
            right_thigh: upload_rich_mesh(&gl, &brute_data.right_thigh),
            right_shin_boot: upload_rich_mesh(&gl, &brute_data.right_shin_boot),
            total_tris: b_tris,
        };
        let seraph_data = gen_seraph_enemy_rig();
        let s_tris = (seraph_data.head.indices.len()
            + seraph_data.torso.indices.len()
            + seraph_data.tail_upper.indices.len()
            + seraph_data.tail_lower.indices.len()
            + seraph_data.left_wing_inner.indices.len()
            + seraph_data.right_wing_inner.indices.len()
            + seraph_data.left_wing_outer.indices.len()
            + seraph_data.right_wing_outer.indices.len()) / 3;
        let seraph_rig = GpuSeraphRig {
            head: upload_rich_mesh(&gl, &seraph_data.head),
            torso: upload_rich_mesh(&gl, &seraph_data.torso),
            tail_upper: upload_rich_mesh(&gl, &seraph_data.tail_upper),
            tail_lower: upload_rich_mesh(&gl, &seraph_data.tail_lower),
            left_wing_inner: upload_rich_mesh(&gl, &seraph_data.left_wing_inner),
            right_wing_inner: upload_rich_mesh(&gl, &seraph_data.right_wing_inner),
            left_wing_outer: upload_rich_mesh(&gl, &seraph_data.left_wing_outer),
            right_wing_outer: upload_rich_mesh(&gl, &seraph_data.right_wing_outer),
            total_tris: s_tris,
        };
        let wp_data = gen_weapon_pack_meshes();
        let weapons = GpuWeaponPack {
            deagle_tris: (wp_data.deagle_frame.indices.len()
                + wp_data.deagle_slide.indices.len()
                + wp_data.deagle_mag.indices.len())
                / 3,
            scythe_tris: wp_data.scythe.indices.len() / 3,
            boomerang_tris: wp_data.boomerang.indices.len() / 3,
            deagle_frame: upload_rich_mesh(&gl, &wp_data.deagle_frame),
            deagle_slide: upload_rich_mesh(&gl, &wp_data.deagle_slide),
            deagle_mag: upload_rich_mesh(&gl, &wp_data.deagle_mag),
            scythe: upload_rich_mesh(&gl, &wp_data.scythe),
            boomerang: upload_rich_mesh(&gl, &wp_data.boomerang),
            gear_pickup: upload_rich_mesh(&gl, &wp_data.gear_pickup),
        };
        let rubble_mesh = upload_mesh(&gl, &gen_rubble_chunk_mesh(0));
        let console_mesh = upload_mesh(&gl, &gen_console_desk_mesh());
        let monitor_mesh = upload_mesh(&gl, &gen_monitor_mesh());
        let lamp_mesh = upload_mesh(&gl, &gen_lamp_fixture_mesh());

        let mut sky_vao = 0;
        unsafe { (gl.glGenVertexArrays)(1, &mut sky_vao); }

        let mut hud_vao = 0;
        let mut hud_vbo = 0;
        unsafe {
            (gl.glGenVertexArrays)(1, &mut hud_vao);
            (gl.glGenBuffers)(1, &mut hud_vbo);
            (gl.glBindVertexArray)(hud_vao);
            (gl.glBindBuffer)(GL_ARRAY_BUFFER, hud_vbo);
            (gl.glBufferData)(GL_ARRAY_BUFFER, (MAX_HUD_VERTS * std::mem::size_of::<HudVert>()) as isize, std::ptr::null(), GL_DYNAMIC_DRAW);
            let st = std::mem::size_of::<HudVert>() as i32;
            (gl.glEnableVertexAttribArray)(0);
            (gl.glVertexAttribPointer)(0, 2, GL_FLOAT, GL_FALSE, st, 0 as *const c_void);
            (gl.glEnableVertexAttribArray)(1);
            (gl.glVertexAttribPointer)(1, 2, GL_FLOAT, GL_FALSE, st, 8 as *const c_void);
            (gl.glEnableVertexAttribArray)(2);
            (gl.glVertexAttribPointer)(2, 4, GL_FLOAT, GL_FALSE, st, 16 as *const c_void);
            (gl.glEnableVertexAttribArray)(3);
            (gl.glVertexAttribPointer)(3, 2, GL_FLOAT, GL_FALSE, st, 32 as *const c_void);
            (gl.glBindVertexArray)(0);
        }

        let u_slab_shadow_texel = uloc(&gl, prog_slab, "u_shadow_texel");
        let u_slab_quality = uloc(&gl, prog_slab, "u_quality");
        let u_ent_model = uloc(&gl, prog_entity, "u_model");
        let u_ent_color = uloc(&gl, prog_entity, "u_color");
        let u_ent_emissive = uloc(&gl, prog_entity, "u_emissive");
        let u_ent_metallic = uloc(&gl, prog_entity, "u_metallic");
        let u_rich_model = uloc(&gl, prog_rich_entity, "u_model");
        let u_rich_tint = uloc(&gl, prog_rich_entity, "u_tint");
        let u_rich_flash = uloc(&gl, prog_rich_entity, "u_flash");
        let u_rich_em_boost = uloc(&gl, prog_rich_entity, "u_emissive_boost");
        let u_sky_inv_vp = uloc(&gl, prog_sky, "u_cam_fwd");
        let u_sky_sun = uloc(&gl, prog_sky, "u_sun_dir");
        let u_sky_bt = uloc(&gl, prog_sky, "u_bullet_time");
        let u_sky_time = uloc(&gl, prog_sky, "u_time");
        let u_blur_dir = uloc(&gl, prog_bloom_blur, "u_dir");
        let u_post_params0 = uloc(&gl, prog_post, "u_params0");
        let u_post_params1 = uloc(&gl, prog_post, "u_params1");
        let u_post_params2 = uloc(&gl, prog_post, "u_params2");
        let u_hud_screen = uloc(&gl, prog_hud, "u_screen");

        let u_slab_concrete = uloc(&gl, prog_slab, "u_concrete_pack");
        let u_slab_shadow = uloc(&gl, prog_slab, "u_shadow_map");
        let u_be_src = uloc(&gl, prog_bloom_extract, "u_scene");
        let u_bb_src = uloc(&gl, prog_bloom_blur, "u_src");
        let u_post_scene = uloc(&gl, prog_post, "u_scene");
        let u_post_bloom = uloc(&gl, prog_post, "u_bloom");
        let u_hud_font = uloc(&gl, prog_hud, "u_font");

        unsafe {
            glEnable(GL_DEPTH_TEST);
            glEnable(GL_CULL_FACE);
            glCullFace(GL_BACK);
            glDepthFunc(GL_LEQUAL as u32);

            (gl.glUseProgram)(prog_slab);
            (gl.glUniform1i)(u_slab_concrete, 0);
            (gl.glUniform1i)(u_slab_shadow, 1);
            (gl.glUniform2f)(u_slab_shadow_texel, 1.0 / shadow_res as f32, 1.0 / shadow_res as f32);
            (gl.glUniform4f)(u_slab_quality, preset.shadow_mode(), preset.triplanar_mode(), preset.max_point_lights() as f32, 0.0);

            (gl.glUseProgram)(prog_bloom_extract);
            (gl.glUniform1i)(u_be_src, 0);

            (gl.glUseProgram)(prog_bloom_blur);
            (gl.glUniform1i)(u_bb_src, 0);

            (gl.glUseProgram)(prog_post);
            (gl.glUniform1i)(u_post_scene, 0);
            (gl.glUniform1i)(u_post_bloom, 1);

            (gl.glUseProgram)(prog_hud);
            (gl.glUniform1i)(u_hud_font, 0);
        }

        Ok(Self {
            gl, w, h, preset, shadow_res,
            prog_sky, prog_shadow, prog_slab, prog_entity, prog_rich_entity, prog_vfx,
            prog_bloom_extract, prog_bloom_blur, prog_post, prog_hud,
            ubo_frame, ubo_light,
            shadow_fbo, shadow_tex, post, concrete_tex, font_tex,
            slab_mesh, slab_inst_vbo, cube_mesh, vfx_vao, vfx_inst_vbo,
            vfx_insts: Vec::with_capacity(512),
            relay_mesh, drone_mesh, stalker_mesh, player_rig, brute_rig, seraph_rig, weapons, rubble_mesh,
            console_mesh, monitor_mesh, lamp_mesh,
            sky_vao,
            hud_vao, hud_vbo, hud_verts: Vec::with_capacity(4096),
            present_buf: Vec::new(),
            present_pbos: [0, 0],
            pbo_w: 0,
            pbo_h: 0,
            pbo_idx: 0,
            pbo_primed: false,
            u_slab_shadow_texel, u_slab_quality,
            u_ent_model, u_ent_color, u_ent_emissive, u_ent_metallic,
            u_rich_model, u_rich_tint, u_rich_flash, u_rich_em_boost,
            u_sky_inv_vp, u_sky_sun, u_sky_bt, u_sky_time,
            u_blur_dir,
            u_post_params0, u_post_params1, u_post_params2,
            u_hud_screen,
            light_vp: Mat4::IDENTITY,
            elapsed_s: 0.0,
            gpu_name,
            last_hud_draws: 0,
            last_vfx_draws: 0,
        })
    }

    pub fn preset(&self) -> GraphicsPreset {
        self.preset
    }

    pub fn hdr_format_name(&self) -> &'static str {
        self.post.format_name
    }

    pub fn set_preset(&mut self, preset: GraphicsPreset) {
        if self.preset == preset {
            return;
        }
        self.preset = preset;
        let want_sres = preset.shadow_res();
        if want_sres > 0 && want_sres != self.shadow_res {
            unsafe {
                (self.gl.glDeleteFramebuffers)(1, &self.shadow_fbo);
                glDeleteTextures(1, &self.shadow_tex);
            }
            let (sf, st) = create_shadow_target(&self.gl, want_sres);
            self.shadow_fbo = sf;
            self.shadow_tex = st;
            self.shadow_res = want_sres;
        }
        destroy_post_targets(&self.gl, &self.post);
        self.post = create_post_targets(&self.gl, self.w, self.h, preset);
        unsafe {
            (self.gl.glUseProgram)(self.prog_slab);
            let sr = self.shadow_res.max(1) as f32;
            (self.gl.glUniform2f)(self.u_slab_shadow_texel, 1.0 / sr, 1.0 / sr);
            (self.gl.glUniform4f)(
                self.u_slab_quality,
                preset.shadow_mode(),
                preset.triplanar_mode(),
                preset.max_point_lights() as f32,
                0.0,
            );
        }
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let nw = w.max(1);
        let nh = h.max(1);
        if nw == self.w && nh == self.h {
            return;
        }
        self.w = nw;
        self.h = nh;
        destroy_post_targets(&self.gl, &self.post);
        self.post = create_post_targets(&self.gl, nw, nh, self.preset);
        self.pbo_primed = false;
    }

    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }

    /// Returns `(triangle_count, articulated_part_count)` for Debug Lab Model ID `0..=7`.
    pub fn rig_stats(&self, model_idx: usize) -> (usize, usize) {
        match model_idx {
            0 => (self.player_rig.total_tris, 14),
            1 | 3 => (self.brute_rig.total_tris, 9),
            2 => (self.seraph_rig.total_tris, 8),
            4 => (self.player_rig.revolver_tris, 4),
            5 => (self.weapons.deagle_tris, 3),
            6 => (self.weapons.scythe_tris, 1),
            _ => (self.weapons.boomerang_tris, 1),
        }
    }

    /// Pass 1: Shadow Map (skipped on Low preset or Menu) + Pass 2: Offscreen HDR/RGBA8 3D Scene
    /// with camera-frustum-culled slabs and Early-Z bunker observation deck foreground on menu screens!
    pub fn begin_frame(
        &mut self,
        view: &FrameView,
        lights: &[PointLight],
        shadow_slabs: &[SlabInstance],
        visible_slabs: &[SlabInstance],
    ) {
        self.elapsed_s = view.elapsed_s;
        self.last_vfx_draws = 0;
        let run_shadows = self.preset.shadow_res() > 0 && !view.skip_shadows && !shadow_slabs.is_empty();
        let focus = Vec3::new(0.0, view.cam_pos.y.max(0.0) * 0.25 + 2.5, 0.0);
        let up = if view.sun_dir.y.abs() > 0.98 { Vec3::Z } else { Vec3::Y };
        let ext = (view.arena_radius * 1.32).clamp(28.0, 64.0);
        let light_pos = focus + view.sun_dir * (ext * 1.55);
        let light_view = Mat4::look_at_rh(light_pos, focus, up);
        let light_proj = Mat4::ortho_rh(-ext, ext, -ext, ext, 4.0, ext * 3.4);
        self.light_vp = light_proj.mul(light_view);

        let fog_density = (0.017 * (22.0 / view.arena_radius.max(20.0)).sqrt()).clamp(0.011, 0.017);
        let fu = FrameUniforms {
            view_proj: view.view_proj,
            light_vp: self.light_vp,
            cam_pos: [view.cam_pos.x, view.cam_pos.y, view.cam_pos.z, 1.0],
            sun_dir_time: [view.sun_dir.x, view.sun_dir.y, view.sun_dir.z, view.elapsed_s],
            fog_params: [0.16, 0.19, 0.22, fog_density],
            fx_params: [view.bullet_time, view.shaft_floor_y, 0.048, view.exposure],
        };

        let max_l = self.preset.max_point_lights().min(MAX_POINT_LIGHTS);
        let mut lu = LightUniforms {
            pos_rad: [[0.0; 4]; MAX_POINT_LIGHTS],
            col_int: [[0.0; 4]; MAX_POINT_LIGHTS],
            count: [lights.len().min(max_l) as i32, 0, 0, 0],
        };
        for (i, l) in lights.iter().take(max_l).enumerate() {
            lu.pos_rad[i] = l.pos_inv_rad_sq;
            lu.col_int[i] = l.color_intensity;
        }

        let n_shadow = shadow_slabs.len().min(MAX_SLAB_INSTANCES);
        let n_vis = visible_slabs.len().min(MAX_SLAB_INSTANCES);
        unsafe {
            (self.gl.glBindBuffer)(GL_UNIFORM_BUFFER, self.ubo_frame);
            (self.gl.glBufferSubData)(GL_UNIFORM_BUFFER, 0, std::mem::size_of::<FrameUniforms>() as isize, &fu as *const _ as *const c_void);
            (self.gl.glBindBuffer)(GL_UNIFORM_BUFFER, self.ubo_light);
            (self.gl.glBufferSubData)(GL_UNIFORM_BUFFER, 0, std::mem::size_of::<LightUniforms>() as isize, &lu as *const _ as *const c_void);

            // Pass 1: Shadow Map (only on Medium/High gameplay!)
            if run_shadows && n_shadow > 0 {
                (self.gl.glBindBuffer)(GL_ARRAY_BUFFER, self.slab_inst_vbo);
                (self.gl.glBufferSubData)(GL_ARRAY_BUFFER, 0, (n_shadow * std::mem::size_of::<SlabInstance>()) as isize, shadow_slabs.as_ptr() as *const c_void);

                (self.gl.glBindFramebuffer)(GL_FRAMEBUFFER, self.shadow_fbo);
                glViewport(0, 0, self.shadow_res, self.shadow_res);
                glClear(GL_DEPTH_BUFFER_BIT);
                glEnable(GL_POLYGON_OFFSET_FILL);
                glPolygonOffset(2.0, 4.0);
                (self.gl.glUseProgram)(self.prog_shadow);
                (self.gl.glBindVertexArray)(self.slab_mesh.vao);
                (self.gl.glDrawElementsInstanced)(GL_TRIANGLES, self.slab_mesh.index_count, GL_UNSIGNED_SHORT, std::ptr::null(), n_shadow as i32);
                glDisable(GL_POLYGON_OFFSET_FILL);
            }

            // Pass 2: Main Offscreen Scene FBO
            (self.gl.glBindFramebuffer)(GL_FRAMEBUFFER, self.post.scene_fbo);
            glDrawBuffer(GL_COLOR_ATTACHMENT0);
            glViewport(0, 0, self.w as i32, self.h as i32);
            glDepthRange(0.0, 1.0);
            glClearColor(0.08, 0.10, 0.12, 1.0);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

            // On Menu screens: draw opaque 3D Bunker Observation Bay foreground FIRST into near depth [0.0, 0.05]
            // so hardware Early-Z completely skips shading occluded sky & arena concrete slab pixels!
            if view.menu_mode {
                glDepthRange(0.0, 0.05);
                self.draw_bunker_deck_early_z(view.cam_pos, view.cam_fwd, view.elapsed_s);
                glDepthRange(0.05, 1.0);
            }

            glDepthMask(GL_FALSE);
            glDisable(GL_CULL_FACE);
            (self.gl.glUseProgram)(self.prog_sky);
            (self.gl.glUniform3f)(self.u_sky_inv_vp, view.cam_fwd.x, view.cam_fwd.y, view.cam_fwd.z);
            (self.gl.glUniform3f)(self.u_sky_sun, view.sun_dir.x, view.sun_dir.y, view.sun_dir.z);
            (self.gl.glUniform1f)(self.u_sky_bt, view.bullet_time);
            (self.gl.glUniform1f)(self.u_sky_time, view.elapsed_s);
            (self.gl.glBindVertexArray)(self.sky_vao);
            glDrawArrays(GL_TRIANGLES, 0, 3);
            glDepthMask(GL_TRUE);
            glEnable(GL_CULL_FACE);

            if n_vis > 0 {
                (self.gl.glBindBuffer)(GL_ARRAY_BUFFER, self.slab_inst_vbo);
                (self.gl.glBufferSubData)(GL_ARRAY_BUFFER, 0, (n_vis * std::mem::size_of::<SlabInstance>()) as isize, visible_slabs.as_ptr() as *const c_void);

                (self.gl.glUseProgram)(self.prog_slab);
                let active_shadow_mode = if run_shadows { self.preset.shadow_mode() } else { 0.0 };
                (self.gl.glUniform4f)(
                    self.u_slab_quality,
                    active_shadow_mode,
                    self.preset.triplanar_mode(),
                    max_l as f32,
                    0.0,
                );
                (self.gl.glActiveTexture)(GL_TEXTURE0);
                glBindTexture(GL_TEXTURE_2D, self.concrete_tex);
                (self.gl.glActiveTexture)(GL_TEXTURE1);
                glBindTexture(GL_TEXTURE_2D, self.shadow_tex);
                (self.gl.glBindVertexArray)(self.slab_mesh.vao);
                (self.gl.glDrawElementsInstanced)(GL_TRIANGLES, self.slab_mesh.index_count, GL_UNSIGNED_SHORT, std::ptr::null(), n_vis as i32);
            }
        }
        self.hud_verts.clear();
    }

    pub fn draw_relay(&self, draw: &ColorMeshDraw) {
        self.draw_entity_mesh(&self.relay_mesh, draw);
    }
    pub fn draw_drone(&self, draw: &ColorMeshDraw) {
        self.draw_entity_mesh(&self.drone_mesh, draw);
    }
    pub fn draw_stalker(&self, draw: &ColorMeshDraw) {
        self.draw_entity_mesh(&self.stalker_mesh, draw);
    }

    /// Renders the 14-part articulated Hybrid Player Unit ("Breacher Exo-Droid" — Model 1 + Model 2 fusion).
    /// Used in Multiplayer remote rival, AI Duel Mimic, Daily Ghost, and Debug Lab!
    pub fn draw_player_rig(&self, p: &PlayerAnimPose) {
        let sc = p.scale;
        let spd = (p.move_speed / 10.5).clamp(0.0, 1.4);
        let ph = p.stride_phase;
        let root_rot = Quat::from_axis_angle(Vec3::Y, p.yaw);
        let ex = p.explode;

        // Helper for exploded-joints inspection offset in Debug Lab
        let exp = |dir: Vec3| -> Vec3 { dir * (ex * 0.42) };

        // Crouch / slide / slam root drop & lean
        let (pelvis_drop, pelvis_pitch, pelvis_roll) = if p.sliding {
            (-0.42, -0.52, -0.18)
        } else if p.slamming {
            (0.08, -0.35, 0.0)
        } else if p.slam_impact > 0.01 {
            (-0.34 * p.slam_impact, -0.40 * p.slam_impact, 0.0)
        } else if !p.grounded {
            (0.04, (p.vel_y * 0.018).clamp(-0.22, 0.18), -p.strafe_right * 0.14)
        } else {
            ((ph * 2.0).sin().abs() * 0.045 * spd, -0.06 * spd, -p.strafe_right * 0.09)
        };

        let pelvis_rot = root_rot.mul(Quat::from_euler_yxz(0.0, pelvis_pitch, pelvis_roll));
        let pelvis_pos = p.pos + Vec3::new(0.0, (0.96 + pelvis_drop) * sc.y, 0.0);

        // Emissive surge during parry / slam / high revolver heat
        let em_boost = 1.0 + p.parry_success * 2.6 + p.slam_impact * 1.4 + if p.slamming { 0.85 } else { 0.0 };
        let flash_v = Vec3::splat(p.flash * 2.1);

        // 1. Pelvis
        self.draw_rich_mesh(
            &self.player_rig.pelvis,
            Mat4::from_trs(pelvis_pos + root_rot.rotate(exp(Vec3::new(0.0, -0.15, 0.0))), pelvis_rot, sc),
            p.tint,
            flash_v,
            em_boost,
        );

        // 2. Torso (pivot +0.10 Y rel pelvis) — counter-twists with sprint, twists into parry sweep & fire recoil!
        let parry_arc = if p.parry_t > 0.001 {
            let s = 1.0 - p.parry_t; // 0 -> 1
            (s * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        let torso_yaw = ph.sin() * 0.09 * spd + parry_arc * 0.34 - p.fire_recoil * 0.10;
        let torso_pitch = (p.aim_pitch * 0.25).clamp(-0.25, 0.28)
            - 0.08 * spd
            + p.fire_recoil * 0.08
            - p.slam_impact * 0.35
            - if p.slamming { 0.25 } else { 0.0 };
        let torso_roll = -p.strafe_right * 0.08 - parry_arc * 0.12;
        let torso_rot = pelvis_rot.mul(Quat::from_euler_yxz(torso_yaw, torso_pitch, torso_roll));
        let torso_pos = pelvis_pos + pelvis_rot.rotate(Vec3::new(0.0, 0.10 * sc.y, 0.0)) + root_rot.rotate(exp(Vec3::new(0.0, 0.18, 0.0)));
        self.draw_rich_mesh(&self.player_rig.torso, Mat4::from_trs(torso_pos, torso_rot, sc), p.tint, flash_v, em_boost);

        // 3. Head (pivot (0, +0.60, -0.02) rel torso) — tracks aim pitch & micro-tilts smoothly!
        let head_pitch = (p.aim_pitch * 0.72).clamp(-0.68, 0.68) + p.fire_recoil * 0.08;
        let head_yaw = -torso_yaw * 0.55;
        let head_rot = torso_rot.mul(Quat::from_euler_yxz(head_yaw, head_pitch, -p.strafe_right * 0.08));
        let head_pos = torso_pos + torso_rot.rotate(Vec3::new(0.0, 0.60 * sc.y, -0.02 * sc.z)) + root_rot.rotate(exp(Vec3::new(0.0, 0.58, 0.0)));
        self.draw_rich_mesh(&self.player_rig.head, Mat4::from_trs(head_pos, head_rot, sc), p.tint, flash_v, em_boost + p.parry_success * 1.2);

        // Reload progress stage curves (shared with FP!)
        let rp = p.reload_p.clamp(0.0, 1.0);
        let open_t = if rp <= 0.001 {
            0.0
        } else if rp < 0.22 {
            (rp / 0.22).clamp(0.0, 1.0)
        } else if rp < 0.78 {
            1.0
        } else {
            ((1.0 - rp) / 0.22).clamp(0.0, 1.0)
        };
        let insert_hand = if rp > 0.42 && rp < 0.84 {
            (((rp - 0.42) / 0.42) * std::f32::consts::PI).sin()
        } else {
            0.0
        };

        // 4 & 5. LEFT ARM + MASSIVE BRUTALIST HYDRAULIC PARRY GAUNTLET
        // Positive pitch = swing forward (-Z), positive roll = inward across chest (+X)
        let (lua_pitch, lua_roll, lfa_pitch, lfa_roll) = if parry_arc > 0.01 {
            // Explosive diagonal forearm parry block across chest!
            (1.18 * parry_arc + 0.18, 0.62 * parry_arc, 0.95 * parry_arc + 0.35, 0.45 * parry_arc)
        } else if insert_hand > 0.01 {
            // Left hand reaches cleanly across to slide fresh cylinder into revolver!
            (0.92 * insert_hand + 0.15, 0.68 * insert_hand, 0.85 * insert_hand + 0.25, 0.35 * insert_hand)
        } else if p.slamming {
            // Raised meteor dive fist!
            (1.75, -0.22, 0.65, 0.20)
        } else if p.slam_impact > 0.01 {
            // Fist smashed down into ground shockwave!
            (0.85 * p.slam_impact, 0.25 * p.slam_impact, 0.45, 0.0)
        } else if p.sliding {
            (-0.35, -0.35, 0.55, 0.15)
        } else {
            let sw = -ph.sin() * 0.55 * spd;
            (0.18 + sw, -0.10, 0.42 + sw.max(0.0) * 0.45, 0.08)
        };
        let l_sh_pos = torso_pos + torso_rot.rotate(Vec3::new(-0.42 * sc.x, 0.44 * sc.y, 0.0)) + root_rot.rotate(exp(Vec3::new(-0.55, 0.20, 0.0)));
        let l_ua_rot = torso_rot.mul(Quat::from_euler_yxz(0.0, lua_pitch, lua_roll));
        self.draw_rich_mesh(&self.player_rig.left_upper_arm, Mat4::from_trs(l_sh_pos, l_ua_rot, sc), p.tint, flash_v, em_boost);

        let l_elb_pos = l_sh_pos + l_ua_rot.rotate(Vec3::new(0.0, -0.32 * sc.y, 0.0)) + root_rot.rotate(exp(Vec3::new(-0.45, -0.05, -0.20)));
        let l_fa_rot = l_ua_rot.mul(Quat::from_euler_yxz(0.0, lfa_pitch, lfa_roll));
        self.draw_rich_mesh(
            &self.player_rig.left_forearm_gauntlet,
            Mat4::from_trs(l_elb_pos, l_fa_rot, sc),
            p.tint,
            flash_v,
            em_boost + parry_arc * 1.4 + p.parry_success * 2.2,
        );

        // 6, 7 & 8. RIGHT ARM + ARTICULATED 3-PART REVOLVER (natural tucked combat grip!)
        let r_aim = (p.aim_pitch * 0.72).clamp(-0.68, 0.78);
        let (rua_pitch, rua_roll, rfa_pitch, rfa_yaw) = if open_t > 0.01 {
            // Tilt revolver inward to inspect barrel break & receive fresh drum!
            (0.55 + 0.16 * open_t, -0.10 - 0.16 * open_t, 0.92 + 0.22 * open_t, -0.35 * open_t)
        } else if p.slamming {
            (1.35, 0.28, 0.55, 0.0)
        } else {
            (
                0.42 + r_aim * 0.65 + p.fire_recoil * 0.22 + ph.sin() * 0.08 * spd,
                0.04,
                1.04 + r_aim * 0.35 + p.fire_recoil * 0.26,
                -0.06,
            )
        };
        let r_sh_pos = torso_pos + torso_rot.rotate(Vec3::new(0.42 * sc.x, 0.44 * sc.y, 0.0)) + root_rot.rotate(exp(Vec3::new(0.55, 0.20, 0.0)));
        let r_ua_rot = torso_rot.mul(Quat::from_euler_yxz(0.0, rua_pitch, rua_roll));
        self.draw_rich_mesh(&self.player_rig.right_upper_arm, Mat4::from_trs(r_sh_pos, r_ua_rot, sc), p.tint, flash_v, em_boost);

        let r_elb_pos = r_sh_pos + r_ua_rot.rotate(Vec3::new(0.0, -0.32 * sc.y, 0.0)) + root_rot.rotate(exp(Vec3::new(0.45, -0.05, -0.20)));
        let r_fa_rot = r_ua_rot.mul(Quat::from_euler_yxz(rfa_yaw, rfa_pitch, -open_t * 0.25));
        self.draw_rich_mesh(&self.player_rig.right_forearm_hand, Mat4::from_trs(r_elb_pos, r_fa_rot, sc), p.tint, flash_v, em_boost);

        // Mount 3-part Revolver cleanly in right mechanical hand!
        let gun_pos = r_elb_pos + r_fa_rot.rotate(Vec3::new(0.0, -0.31 * sc.y, -0.14 * sc.z)) + root_rot.rotate(exp(Vec3::new(0.32, 0.0, -0.45)));
        let gun_rot = r_fa_rot.mul(Quat::from_euler_yxz(0.06, -1.46 + p.fire_recoil * 0.24, open_t * 0.42));
        let gun_sc = sc * 1.15;
        self.draw_articulated_revolver(gun_pos, gun_rot, gun_sc, p.cyl_angle, rp, p.heat, p.flash, p.tint, ex);

        // 9, 10, 11, 12. ARTICULATED 2-JOINT PARKOUR LEGS (Left/Right Thigh -> Shin/Boot)
        let (lt_p, ls_p, rt_p, rs_p) = if p.kick_t > 0.01 {
            // Hydraulic front leg kick extension!
            let k = (p.kick_t * std::f32::consts::PI).sin();
            (-0.22 * k, -0.28 * k, 1.38 * k, -0.15 * k)
        } else if p.sliding {
            // Low stylish parkour power-slide (right leg extended forward, left tucked under)
            (0.45, -1.35, 1.18, -0.22)
        } else if p.slamming {
            // Meteor stomp dive (knees cocked/driven down!)
            (0.65, -0.95, 0.42, -0.75)
        } else if p.slam_impact > 0.01 {
            // Heavy knee-bend impact absorption
            (0.85 * p.slam_impact, -1.25 * p.slam_impact, 0.85 * p.slam_impact, -1.25 * p.slam_impact)
        } else if !p.grounded {
            // Airborne parkour tuck
            (0.68, -0.98, 0.26, -0.58)
        } else if spd > 0.08 {
            // Crisp natural 2-joint sprinting stride (knees ALWAYS bend backward = negative pitch!)
            let l_sw = ph.sin();
            let r_sw = -l_sw;
            let lt = l_sw * 0.62 * spd.min(1.15);
            let rt = r_sw * 0.62 * spd.min(1.15);
            let ls = -((-l_sw).max(0.0) * 0.92 + l_sw.max(0.0) * 0.28) * spd.min(1.15);
            let rs = -((-r_sw).max(0.0) * 0.92 + r_sw.max(0.0) * 0.28) * spd.min(1.15);
            (lt, ls, rt, rs)
        } else {
            // Confident combat idle stance
            (0.06, -0.10, -0.06, -0.08)
        };

        for (side, t_pitch, s_pitch, thigh_mesh, shin_mesh) in [
            (-1.0f32, lt_p, ls_p, &self.player_rig.left_thigh, &self.player_rig.left_shin_boot),
            (1.0f32, rt_p, rs_p, &self.player_rig.right_thigh, &self.player_rig.right_shin_boot),
        ] {
            let hip_pos = pelvis_pos
                + pelvis_rot.rotate(Vec3::new(side * 0.17 * sc.x, -0.02 * sc.y, 0.0))
                + root_rot.rotate(exp(Vec3::new(side * 0.24, -0.32, 0.0)));
            let thigh_rot = root_rot.mul(Quat::from_euler_yxz(side * -0.04, t_pitch, side * -0.03));
            self.draw_rich_mesh(thigh_mesh, Mat4::from_trs(hip_pos, thigh_rot, sc), p.tint, flash_v, em_boost);

            let knee_pos = hip_pos
                + thigh_rot.rotate(Vec3::new(0.0, -0.44 * sc.y, 0.0))
                + root_rot.rotate(exp(Vec3::new(side * 0.28, -0.58, 0.0)));
            let shin_rot = thigh_rot.mul(Quat::from_euler_yxz(0.0, s_pitch, 0.0));
            self.draw_rich_mesh(
                shin_mesh,
                Mat4::from_trs(knee_pos, shin_rot, sc),
                p.tint,
                flash_v,
                em_boost + if side > 0.0 { p.kick_t * 1.8 } else { 0.0 },
            );
        }
    }

    /// Shared 3-part articulated Revolver renderer (Receiver + Hinged Top-Break Barrel + Ejecting/Swapping 6-Shot Cylinder).
    /// Used in First-Person Viewmodel, Third-Person Player Rig, and Debug Lab Revolver Close-Up!
    #[allow(clippy::too_many_arguments)]
    fn draw_articulated_revolver(
        &self,
        pos: Vec3,
        rot: Quat,
        scale: Vec3,
        cyl_angle: f32,
        reload_p: f32,
        heat: f32,
        flash: f32,
        tint: Vec3,
        explode: f32,
    ) {
        let flash_v = Vec3::splat(flash * 2.1);
        let heat_boost = 1.0 + heat * heat * 2.2;

        // 4-stage barrel-break & cylinder-swap choreography over reload_p in 0.0..=1.0
        let open_t = if reload_p <= 0.001 {
            0.0
        } else if reload_p < 0.22 {
            let u = reload_p / 0.22;
            u * u * (3.0 - 2.0 * u)
        } else if reload_p < 0.78 {
            1.0
        } else {
            let u = ((reload_p - 0.78) / 0.16).clamp(0.0, 1.0);
            1.0 - u * u * (3.0 - 2.0 * u)
        };

        // 1. Receiver / Grip Frame
        let rec_pos = pos + rot.rotate(Vec3::new(0.0, 0.0, explode * 0.14 * scale.z));
        self.draw_rich_mesh(
            &self.player_rig.revolver_receiver,
            Mat4::from_trs(rec_pos, rot, scale),
            tint,
            flash_v,
            1.0 + heat * 0.5,
        );

        // 2. Top-Break Hinged Barrel Assembly (hinge pin at (0.0, -0.025, -0.095) rel receiver!)
        // Negative X rotation tips the -Z barrel cleanly DOWNWARD (-60 deg)!
        let break_angle = -1.04 * open_t;
        let hinge_local = Vec3::new(0.0, -0.025, -0.095 - explode * 0.24);
        let hinge_pos = pos + rot.rotate(hinge_local.mul_vec(scale));
        let barrel_rot = rot.mul(Quat::from_axis_angle(Vec3::X, break_angle));
        self.draw_rich_mesh(
            &self.player_rig.revolver_barrel,
            Mat4::from_trs(hinge_pos, barrel_rot, scale),
            tint,
            flash_v,
            1.0 + heat * 0.65,
        );

        // 3. 6-Shot Fluted Cylinder / Drum (breaks open -> ejects spent drum -> inserts fresh cool drum -> spins!)
        let cyl_hinge_local = Vec3::new(0.0, 0.037, 0.053); // Exact mount relative to barrel hinge!
        let (cyl_pos, cyl_rot, cyl_em_boost, cyl_tint) = if reload_p <= 0.001 {
            let cpos = hinge_pos + barrel_rot.rotate((cyl_hinge_local + Vec3::new(-explode * 0.18, explode * 0.12, 0.0)).mul_vec(scale));
            (cpos, barrel_rot.mul(Quat::from_axis_angle(Vec3::Z, cyl_angle)), heat_boost, tint)
        } else if reload_p < 0.22 {
            // Rides hinge open cleanly
            let cpos = hinge_pos + barrel_rot.rotate(cyl_hinge_local.mul_vec(scale));
            (cpos, barrel_rot.mul(Quat::from_axis_angle(Vec3::Z, cyl_angle)), heat_boost, tint)
        } else if reload_p < 0.46 {
            // Spent cylinder slides back out of breech & drops away spinning!
            let e = ((reload_p - 0.22) / 0.24).clamp(0.0, 1.0);
            let slide = Vec3::new(-0.08 * e, -0.24 * e * e, 0.11 * e);
            let cpos = hinge_pos + barrel_rot.rotate((cyl_hinge_local + slide).mul_vec(scale));
            let erot = barrel_rot.mul(Quat::from_euler_yxz(e * 1.4, -e * 0.8, cyl_angle + e * 6.5));
            (cpos, erot, heat_boost * (1.0 - e * 0.35), tint)
        } else if reload_p < 0.78 {
            // Fresh cool gleaming cylinder enters from bottom-left carried by left gauntlet & locks in with spin!
            let ins = ((reload_p - 0.46) / 0.26).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - ins) * (1.0 - ins);
            let spin_t = ((reload_p - 0.68) / 0.10).clamp(0.0, 1.0);
            let enter_off = Vec3::new(-0.22 * (1.0 - ease), -0.14 * (1.0 - ease), 0.10 * (1.0 - ease));
            let cpos = hinge_pos + barrel_rot.rotate((cyl_hinge_local + enter_off).mul_vec(scale));
            let irot = barrel_rot.mul(Quat::from_axis_angle(Vec3::Z, cyl_angle + spin_t * std::f32::consts::TAU));
            (cpos, irot, 1.15, tint.mul_vec(Vec3::new(0.95, 1.02, 1.08)))
        } else {
            // Seated fresh cylinder snaps shut with barrel!
            let cpos = hinge_pos + barrel_rot.rotate(cyl_hinge_local.mul_vec(scale));
            (cpos, barrel_rot.mul(Quat::from_axis_angle(Vec3::Z, cyl_angle)), 1.0, tint)
        };

        // Subtle emissive hot-brass flash when revolver heat is high
        let cyl_flash = flash_v + if reload_p < 0.46 && heat > 0.35 {
            Vec3::new(heat * heat * 0.55, heat * heat * 0.16, 0.02)
        } else {
            Vec3::ZERO
        };
        self.draw_rich_mesh(
            &self.player_rig.revolver_cylinder,
            Mat4::from_trs(cyl_pos, cyl_rot, scale),
            cyl_tint,
            cyl_flash,
            cyl_em_boost,
        );
    }

    /// Renders the upgraded 9-part articulated Enemy 1 (Armored Reptilian Brute / Monolith Warlord)
    /// with separate tracking head, 2-joint legs, quad-cannon rotary recoil, close-range MELEE KICK, stun & flinch!
    pub fn draw_brute_enemy(&self, p: &BruteAnimPose) {
        let sc = p.scale;
        let m = p.move_frac.clamp(0.0, 1.25);
        let root_rot = Quat::from_axis_angle(Vec3::Y, p.yaw);
        let ex = p.explode;
        let exp = |dir: Vec3| -> Vec3 { dir * (ex * 0.48) };

        let kick_wu = (p.kick_windup / 0.34).clamp(0.0, 1.0); // 1 -> 0 while winding up; progress = 1 - kick_wu
        let kick_wu_p = if p.kick_windup > 0.001 { 1.0 - kick_wu } else { 0.0 };
        let kick_act = if p.kick_active > 0.001 {
            ((p.kick_active / 0.24).clamp(0.0, 1.0) * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        let stun_sway = if p.stun_t > 0.01 { (p.stun_t * 14.0).sin() * 0.22 } else { 0.0 };
        let bob = (p.stride_phase * 2.0).sin().abs() * 0.055 * m;

        let pelvis_pitch = -0.04 * m - kick_wu_p * 0.14 + kick_act * 0.24 - p.flinch_t * 0.18;
        let pelvis_rot = root_rot.mul(Quat::from_euler_yxz(stun_sway * 0.5, pelvis_pitch, stun_sway));
        let pelvis_pos = p.pos + Vec3::new(0.0, (0.88 + bob) * sc.y, 0.0);

        let em_boost = 1.0 + p.charge * 1.25 + p.fire_recoil * 0.9 + kick_act * 1.3;
        let flash_v = Vec3::splat(p.flash * 2.1);

        // 1. Pelvis
        self.draw_rich_mesh(
            &self.brute_rig.pelvis,
            Mat4::from_trs(pelvis_pos + root_rot.rotate(exp(Vec3::new(0.0, -0.15, 0.0))), pelvis_rot, sc),
            p.tint,
            flash_v,
            em_boost,
        );

        // 2. Torso & Massive Pauldrons (pivot +0.12 Y rel pelvis)
        let torso_lean = -0.07 * m + p.fire_recoil * 0.14 - p.charge * 0.10 + kick_act * 0.28 - kick_wu_p * 0.12 + p.flinch_t * 0.26;
        let torso_twist = p.stride_phase.sin() * 0.07 * m + p.fire_recoil * 0.12 - kick_act * 0.35 + stun_sway;
        let torso_rot = pelvis_rot.mul(Quat::from_euler_yxz(torso_twist, torso_lean, stun_sway * 0.6));
        let torso_pos = pelvis_pos + pelvis_rot.rotate(Vec3::new(0.0, 0.12 * sc.y, 0.0)) + root_rot.rotate(exp(Vec3::new(0.0, 0.22, 0.0)));
        self.draw_rich_mesh(&self.brute_rig.torso, Mat4::from_trs(torso_pos, torso_rot, sc), p.tint, flash_v, em_boost);

        // 3. Separate Articulated Reptilian Head (tracks player pitch/yaw, snarls forward on charge, snaps back on hit!)
        let head_pitch = (p.aim_pitch * 0.65).clamp(-0.50, 0.55) - p.charge * 0.14 + p.flinch_t * 0.38;
        let head_yaw = -torso_twist * 0.65 + stun_sway * 0.8;
        let head_rot = torso_rot.mul(Quat::from_euler_yxz(head_yaw, head_pitch, -stun_sway * 0.5));
        let head_pos = torso_pos + torso_rot.rotate(Vec3::new(0.0, 0.72 * sc.y, -0.08 * sc.z)) + root_rot.rotate(exp(Vec3::new(0.0, 0.62, -0.12)));
        self.draw_rich_mesh(&self.brute_rig.head, Mat4::from_trs(head_pos, head_rot, sc), p.tint, flash_v, em_boost);

        // 4. Articulated Right Quad-Barrel Arm Cannon (tracks aim pitch, recoils, rolls slightly on quad index!)
        let r_recoil_kick = torso_rot.rotate(Vec3::new(0.0, 0.0, p.fire_recoil * 0.17 * sc.z));
        let r_pos = torso_pos
            + torso_rot.rotate(Vec3::new(0.56 * sc.x, 0.44 * sc.y, -0.02 * sc.z))
            + r_recoil_kick
            + root_rot.rotate(exp(Vec3::new(0.58, 0.15, -0.18)));
        let cannon_pitch = (p.aim_pitch - 0.10).clamp(-0.62, 0.62) + p.fire_recoil * 0.24 - kick_act * 0.35;
        let cannon_roll_wobble = (p.cannon_roll).sin() * 0.08 * p.fire_recoil;
        let r_rot = torso_rot.mul(Quat::from_euler_yxz(0.06, cannon_pitch, cannon_roll_wobble - kick_act * 0.25));
        self.draw_rich_mesh(
            &self.brute_rig.right_arm_cannon,
            Mat4::from_trs(r_pos, r_rot, sc),
            p.tint,
            flash_v,
            em_boost + p.charge * 0.65,
        );

        // 5. Articulated Left Clawed Gauntlet Arm (counter-swings on stride, spreads wide on melee kick, guards on charge!)
        let l_pos = torso_pos
            + torso_rot.rotate(Vec3::new(-0.62 * sc.x, 0.44 * sc.y, -0.02 * sc.z))
            + root_rot.rotate(exp(Vec3::new(-0.58, 0.15, 0.0)));
        let l_pitch = p.stride_phase.sin() * 0.40 * m - p.fire_recoil * 0.20 + p.charge * 0.28 - kick_act * 0.42 + kick_wu_p * 0.55;
        let l_roll = 0.06 - kick_act * 0.45 - p.flinch_t * 0.32;
        let l_rot = torso_rot.mul(Quat::from_euler_yxz(0.06, l_pitch, l_roll));
        self.draw_rich_mesh(&self.brute_rig.left_arm, Mat4::from_trs(l_pos, l_rot, sc), p.tint, flash_v, em_boost);

        // 6, 7, 8, 9. Articulated 2-Joint Legs (Heavy Stomp Stride + Dramatic Close-Range Melee Kick!)
        let l_sw = p.stride_phase.sin();
        let r_sw = -l_sw;
        let (lt_p, ls_p, rt_p, rs_p) = if kick_act > 0.01 {
            // Explosive right-leg brutalist hydraulic snap-kick!
            (-0.18 * kick_act, -0.25 * kick_act, 1.48 * kick_act, -0.10 * kick_act)
        } else if kick_wu_p > 0.01 {
            // Leg cocks sharply back & up with bent knee telegraphing the kick!
            (0.12 * kick_wu_p, -0.20 * kick_wu_p, -0.58 * kick_wu_p, -1.05 * kick_wu_p)
        } else {
            let lt = l_sw * 0.46 * m;
            let rt = r_sw * 0.46 * m;
            let ls = -((-l_sw).max(0.0) * 0.72 + l_sw.max(0.0) * 0.18) * m;
            let rs = -((-r_sw).max(0.0) * 0.72 + r_sw.max(0.0) * 0.18) * m;
            (lt, ls, rt, rs)
        };

        for (side, t_pitch, s_pitch, thigh_mesh, shin_mesh) in [
            (-1.0f32, lt_p, ls_p, &self.brute_rig.left_thigh, &self.brute_rig.left_shin_boot),
            (1.0f32, rt_p, rs_p, &self.brute_rig.right_thigh, &self.brute_rig.right_shin_boot),
        ] {
            let hip_pos = pelvis_pos
                + root_rot.rotate(Vec3::new(side * 0.28 * sc.x, -0.04 * sc.y, 0.0))
                + root_rot.rotate(exp(Vec3::new(side * 0.30, -0.32, 0.0)));
            let thigh_rot = root_rot.mul(Quat::from_euler_yxz(0.0, t_pitch, 0.0));
            self.draw_rich_mesh(thigh_mesh, Mat4::from_trs(hip_pos, thigh_rot, sc), p.tint, flash_v, em_boost);

            let knee_pos = hip_pos
                + thigh_rot.rotate(Vec3::new(side * 0.03 * sc.x, -0.40 * sc.y, -0.02 * sc.z))
                + root_rot.rotate(exp(Vec3::new(side * 0.34, -0.60, 0.0)));
            let shin_rot = thigh_rot.mul(Quat::from_euler_yxz(0.0, s_pitch, 0.0));
            let boot_boost = em_boost + if side > 0.0 { (kick_wu_p + kick_act) * 1.8 } else { 0.0 };
            self.draw_rich_mesh(shin_mesh, Mat4::from_trs(knee_pos, shin_rot, sc), p.tint, flash_v, boot_boost);
        }
    }

    /// Renders the upgraded 8-part articulated Enemy 2 (Gilded-Obsidian Seraphic Winged Construct)
    /// with independent tracking helmet, 2-segment sinusoidal whip-tail, charge wing-spread, dive fold & hit spin!
    pub fn draw_seraph_enemy(&self, p: &SeraphAnimPose) {
        let sc = p.scale;
        let ex = p.explode;
        let exp = |dir: Vec3| -> Vec3 { dir * (ex * 0.45) };

        let spin_flinch = p.flinch_t * 0.55;
        let pitch_tilt = -0.10 - p.dive_sweep * 0.30 + (p.wing_phase * 0.5).sin() * 0.06 + p.fire_recoil * 0.22;
        let core_rot = Quat::from_euler_yxz(
            p.yaw + spin_flinch,
            pitch_tilt,
            (p.bank_roll + spin_flinch * 0.6).clamp(-0.62, 0.62),
        );
        let hover_bob = Vec3::new(0.0, p.wing_phase.sin() * 0.09 * sc.y, 0.0);
        let core_pos = p.pos + hover_bob;

        let em_boost = 1.0 + p.charge * 1.55 + p.fire_recoil * 0.85;
        let flash_v = Vec3::splat(p.flash * 2.1);

        // 1. Obsidian Teardrop Torso & Glowing Crimson Cruciform Sigil
        self.draw_rich_mesh(&self.seraph_rig.torso, Mat4::from_trs(core_pos, core_rot, sc), p.tint, flash_v, em_boost);

        // 2. Separate Articulated Gilded Needle-Crest Helmet (independently tracks player pitch & tilts gracefully!)
        let head_pitch = (p.aim_pitch * 0.70 - pitch_tilt * 0.6).clamp(-0.55, 0.55);
        let head_roll = -p.bank_roll * 0.55 + (p.wing_phase * 0.7).cos() * 0.06;
        let head_rot = core_rot.mul(Quat::from_euler_yxz(0.0, head_pitch, head_roll));
        let head_pos = core_pos + core_rot.rotate(Vec3::new(0.0, 0.26 * sc.y, 0.0) + exp(Vec3::new(0.0, 0.55, 0.0)));
        self.draw_rich_mesh(&self.seraph_rig.head, Mat4::from_trs(head_pos, head_rot, sc), p.tint, flash_v, em_boost + p.charge * 0.7);

        // 3 & 4. Articulated 2-Segment Floating Whip-Tail (phase-lagged sinusoidal trail!)
        let tail1_pos = core_pos + core_rot.rotate(Vec3::new(0.0, -0.54 * sc.y, 0.0) + exp(Vec3::new(0.0, -0.40, 0.10)));
        let tail1_rot = core_rot.mul(Quat::from_euler_yxz(
            0.0,
            0.12 + p.dive_sweep * 0.34 + (p.wing_phase - 0.65).sin() * 0.16,
            -p.bank_roll * 0.45,
        ));
        self.draw_rich_mesh(&self.seraph_rig.tail_upper, Mat4::from_trs(tail1_pos, tail1_rot, sc), p.tint, flash_v, em_boost);

        let tail2_pos = tail1_pos + tail1_rot.rotate(Vec3::new(0.0, -0.26 * sc.y, 0.02 * sc.z) + exp(Vec3::new(0.0, -0.45, 0.14)));
        let tail2_rot = tail1_rot.mul(Quat::from_euler_yxz(
            0.0,
            0.10 + p.dive_sweep * 0.28 + (p.wing_phase - 1.35).sin() * 0.26,
            -p.bank_roll * 0.35,
        ));
        self.draw_rich_mesh(&self.seraph_rig.tail_lower, Mat4::from_trs(tail2_pos, tail2_rot, sc), p.tint, flash_v, em_boost);

        // 5, 6, 7, 8. Floating Segmented Inner & Outer Wings
        // Charge spreads wings majestically wide; Dive folds them razor-swept backward; Fire snaps them back!
        let flap_inner = p.wing_phase.sin() * 0.22 + p.dive_sweep * 0.16 + p.charge * 0.26;
        let flap_outer = (p.wing_phase - 0.55).sin() * 0.36 + p.dive_sweep * 0.28 + p.charge * 0.34 - p.fire_recoil * 0.32;
        let sweep_y = 0.14 + p.dive_sweep * 0.48 - p.charge * 0.28 + p.fire_recoil * 0.36 + (p.wing_phase - 0.3).cos() * 0.12;

        for (side, inner_mesh, outer_mesh) in [
            (-1.0f32, &self.seraph_rig.left_wing_inner, &self.seraph_rig.left_wing_outer),
            (1.0f32, &self.seraph_rig.right_wing_inner, &self.seraph_rig.right_wing_outer),
        ] {
            let in_local = Vec3::new(
                side * (0.36 + p.charge * 0.08) * sc.x,
                (-0.02 + flap_inner * 0.12) * sc.y,
                0.02 * sc.z,
            ) + exp(Vec3::new(side * 0.45, 0.05, 0.0));
            let in_pos = core_pos + core_rot.rotate(in_local);
            let in_rot = core_rot.mul(Quat::from_euler_yxz(side * -sweep_y * 0.45, 0.0, side * flap_inner));
            self.draw_rich_mesh(inner_mesh, Mat4::from_trs(in_pos, in_rot, sc), p.tint, flash_v, em_boost);

            let out_local = Vec3::new(
                side * (1.04 + p.charge * 0.14) * sc.x,
                (0.16 + flap_inner * 0.34 + flap_outer * 0.12) * sc.y,
                (0.05 + sweep_y * 0.28) * sc.z,
            ) + exp(Vec3::new(side * 0.95, 0.18, 0.08));
            let out_pos = core_pos + core_rot.rotate(out_local);
            let out_rot = core_rot.mul(Quat::from_euler_yxz(side * -sweep_y, 0.0, side * flap_outer));
            self.draw_rich_mesh(
                outer_mesh,
                Mat4::from_trs(out_pos, out_rot, sc),
                p.tint,
                flash_v,
                em_boost + p.charge * 0.65,
            );
        }
    }

    /// Oversized close-up Weapon & Parry Gauntlet Showcase for Debug Lab Model #5.
    pub fn draw_revolver_debug_showcase(
        &self,
        center: Vec3,
        cyl_angle: f32,
        reload_p: f32,
        parry_t: f32,
        heat: f32,
        explode: f32,
    ) {
        let gun_pos = center + Vec3::new(0.28, 1.18, 0.0);
        let gun_rot = Quat::from_euler_yxz(0.25, 0.06, 0.0);
        self.draw_articulated_revolver(gun_pos, gun_rot, Vec3::splat(2.35), cyl_angle, reload_p, heat, 0.0, Vec3::ONE, explode);

        // Heroic left parry gauntlet displayed alongside revolver!
        let p_arc = (parry_t * std::f32::consts::PI).sin();
        let arm_pos = center + Vec3::new(-0.56 + p_arc * 0.18, 1.24 + p_arc * 0.12, 0.16 - p_arc * 0.18);
        let arm_rot = Quat::from_euler_yxz(-0.22 - p_arc * 0.45, 1.38 + p_arc * 0.18, 0.42 + p_arc * 0.25);
        self.draw_rich_mesh(
            &self.player_rig.left_forearm_gauntlet,
            Mat4::from_trs(arm_pos, arm_rot, Vec3::splat(1.75)),
            Vec3::ONE,
            Vec3::ZERO,
            1.0 + p_arc * 2.4,
        );
    }

    /// Renders the 3-part articulated Ricochet Deagle (Frame + Reciprocating Slide + Detachable 7-Round Mag).
    #[allow(clippy::too_many_arguments)]
    fn draw_articulated_deagle(
        &self,
        pos: Vec3,
        rot: Quat,
        scale: Vec3,
        slide_kick: f32,
        reload_p: f32,
        flash: f32,
        tint: Vec3,
        explode: f32,
    ) {
        let flash_v = Vec3::splat(flash * 2.0);
        // 1. Fixed heavy frame & triangular barrel hood
        self.draw_rich_mesh(&self.weapons.deagle_frame, Mat4::from_trs(pos, rot, scale), tint, flash_v, 1.15);

        // 2. Reciprocating chrome slide (blows back on shot; locks back during mag swap!)
        let lock_back = if reload_p > 0.08 && reload_p < 0.84 { 1.0 } else { 0.0 };
        let slide_pull = (slide_kick.max(lock_back)) * 0.056;
        let slide_off = Vec3::new(0.0, explode * 0.14, slide_pull + explode * 0.12).mul_vec(scale);
        self.draw_rich_mesh(
            &self.weapons.deagle_slide,
            Mat4::from_trs(pos + rot.rotate(slide_off), rot, scale),
            tint,
            flash_v,
            1.15,
        );

        // 3. Extended 7-round mag (drops out cleanly & slams back in during reload!)
        let mag_drop = if reload_p <= 0.01 {
            0.0
        } else if reload_p < 0.42 {
            let u = (reload_p / 0.42).clamp(0.0, 1.0);
            u * u * 0.28
        } else if reload_p < 0.78 {
            let u = ((reload_p - 0.42) / 0.36).clamp(0.0, 1.0);
            (1.0 - u) * (1.0 - u) * 0.28
        } else {
            0.0
        };
        let mag_off = Vec3::new(0.0, -mag_drop - explode * 0.24, mag_drop * 0.26 + explode * 0.06).mul_vec(scale);
        self.draw_rich_mesh(
            &self.weapons.deagle_mag,
            Mat4::from_trs(pos + rot.rotate(mag_off), rot, scale),
            tint,
            flash_v,
            1.05,
        );
    }

    pub fn draw_deagle_debug_showcase(&self, center: Vec3, slide_kick: f32, reload_p: f32, explode: f32) {
        let pos = center + Vec3::new(0.0, 1.18, 0.15);
        let rot = Quat::from_euler_yxz(0.35, 0.04, 0.0);
        self.draw_articulated_deagle(pos, rot, Vec3::splat(2.75), slide_kick, reload_p, 0.0, Vec3::ONE, explode);
    }

    pub fn draw_scythe_debug_showcase(&self, center: Vec3, anim_idx: usize, t: f32, action_t: f32) {
        let rot = match anim_idx {
            1 => {
                // 3-hit dash-combo cleave preview matching combat choreography!
                let s = if action_t > 0.01 { 1.0 - action_t } else { (t * 0.95).fract() };
                Quat::from_euler_yxz(-0.9 + s * 2.5, 0.18 - (s * std::f32::consts::PI).sin() * 0.45, -0.5 + (s * std::f32::consts::PI).sin() * 0.85)
            }
            2 => Quat::from_euler_yxz(0.25, t * 14.0, 0.55),
            _ => Quat::from_euler_yxz(0.35, 0.06, -0.18),
        };
        self.draw_rich_mesh(
            &self.weapons.scythe,
            Mat4::from_trs(center + Vec3::new(0.0, 1.04, 0.0), rot, Vec3::splat(1.06)),
            Vec3::ONE,
            Vec3::ZERO,
            1.25,
        );
    }

    pub fn draw_boomerang_debug_showcase(&self, center: Vec3, anim_idx: usize, t: f32) {
        match anim_idx {
            1 => {
                let rot = Quat::from_euler_yxz(t * 16.0, 0.22, 0.14);
                self.draw_rich_mesh(
                    &self.weapons.boomerang,
                    Mat4::from_trs(center + Vec3::new(0.0, 1.18, 0.0), rot, Vec3::splat(2.15)),
                    Vec3::ONE,
                    Vec3::ZERO,
                    1.2,
                );
            }
            2 => {
                for (ox, oz, sgn) in [(0.0f32, -0.55f32, 0.0f32), (-0.75, 0.15, -1.0), (0.75, 0.15, 1.0)] {
                    let rot = Quat::from_euler_yxz(t * 18.0 + sgn, 0.15, sgn * 0.22);
                    self.draw_rich_mesh(
                        &self.weapons.boomerang,
                        Mat4::from_trs(center + Vec3::new(ox, 1.18, oz), rot, Vec3::splat(1.45)),
                        Vec3::ONE,
                        Vec3::ZERO,
                        1.25,
                    );
                }
            }
            _ => {
                let rot = Quat::from_euler_yxz(0.45, 0.85, 0.30);
                self.draw_rich_mesh(
                    &self.weapons.boomerang,
                    Mat4::from_trs(center + Vec3::new(0.0, 1.18, 0.0), rot, Vec3::splat(2.25)),
                    Vec3::ONE,
                    Vec3::ZERO,
                    1.15,
                );
            }
        }
    }

    /// World-space 3D renderer for the Thrown / Bouncing / Floor-Embedded Bone-Spine Scythe!
    pub fn draw_world_scythe(&self, pos: Vec3, rot: Quat, scale: f32, flash: Vec3, em_boost: f32) {
        self.draw_rich_mesh(
            &self.weapons.scythe,
            Mat4::from_trs(pos, rot, Vec3::splat(scale)),
            Vec3::ONE,
            flash,
            em_boost,
        );
    }

    /// World-space 3D renderer for flying/returning Edged Boomerangs!
    pub fn draw_world_boomerang(&self, pos: Vec3, rot: Quat, scale: f32, em_boost: f32) {
        self.draw_rich_mesh(
            &self.weapons.boomerang,
            Mat4::from_trs(pos, rot, Vec3::splat(scale)),
            Vec3::ONE,
            Vec3::ZERO,
            em_boost,
        );
    }

    /// World-space 3D renderer for spinning Mechanical Repair Gear Cogs dropped by enemies!
    pub fn draw_world_gear(&self, pos: Vec3, rot: Quat, scale: f32, em_boost: f32) {
        self.draw_rich_mesh(
            &self.weapons.gear_pickup,
            Mat4::from_trs(pos, rot, Vec3::splat(scale)),
            Vec3::ONE,
            Vec3::ZERO,
            em_boost,
        );
    }

    /// Renders a clean brutalist calibration pedestal + optional range/hitbox overlays for Debug Lab.
    pub fn draw_debug_stage(&mut self, model_idx: usize, show_ranges: bool, elapsed_s: f32) {
        // Multi-tiered brutalist dark steel calibration turntable pedestal
        self.draw_entity_mesh(&self.cube_mesh, &ColorMeshDraw {
            model: Mat4::from_trs(Vec3::new(0.0, -0.22, 0.0), Quat::IDENTITY, Vec3::new(3.8, 0.44, 3.8)),
            color: Vec3::new(0.08, 0.09, 0.11),
            emissive: Vec3::ZERO,
            metallic: 0.72,
        });
        self.draw_entity_mesh(&self.cube_mesh, &ColorMeshDraw {
            model: Mat4::from_trs(Vec3::new(0.0, -0.02, 0.0), Quat::from_axis_angle(Vec3::Y, std::f32::consts::FRAC_PI_4), Vec3::new(2.75, 0.04, 2.75)),
            color: Vec3::new(0.14, 0.16, 0.19),
            emissive: Vec3::ZERO,
            metallic: 0.80,
        });
        // Subtle recessed floor calibration crosshairs
        for (sx, sz) in [(6.5f32, 0.04f32), (0.04, 6.5)] {
            self.draw_entity_mesh(&self.cube_mesh, &ColorMeshDraw {
                model: Mat4::from_trs(Vec3::new(0.0, 0.005, 0.0), Quat::IDENTITY, Vec3::new(sx, 0.01, sz)),
                color: Vec3::new(0.18, 0.65, 0.78),
                emissive: Vec3::new(0.12, 0.52, 0.68),
                metallic: 0.2,
            });
        }
        // Optional hitbox & combat range rings (melee kick radius / collision cylinder)
        if show_ranges {
            let mut ring_vfx = Vec::with_capacity(40);
            let segs = 24;
            let (inner_r, inner_col) = match model_idx {
                0 => (0.48f32, [0.22, 0.88, 1.0, 0.55]),
                1 => (0.90f32, [1.0, 0.55, 0.12, 0.55]),
                2 => (0.95f32, [1.0, 0.15, 0.25, 0.55]),
                3 => (1.28f32, [1.0, 0.45, 0.10, 0.55]),
                _ => (0.65f32, [0.22, 0.88, 1.0, 0.45]),
            };
            let outer_r = match model_idx {
                1 => 3.7f32, // Stalker melee kick reach!
                3 => 4.1f32, // Monolith stomp reach!
                0 => 4.2f32, // Player parry/kick reach!
                _ => 2.4f32,
            };
            for (rad, col, y) in [(inner_r, inner_col, 0.04), (outer_r, [0.95, 0.68, 0.18, 0.36], 0.03)] {
                let seg_len = (std::f32::consts::TAU * rad) / segs as f32 * 0.72;
                for i in 0..segs {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU + elapsed_s * 0.15;
                    let px = a.cos() * rad;
                    let pz = a.sin() * rad;
                    ring_vfx.push(VfxBox {
                        pos: Vec3::new(px, y, pz),
                        rot: Quat::from_axis_angle(Vec3::Y, -a),
                        scale: Vec3::new(0.035, 0.025, seg_len),
                        color: col,
                    });
                }
            }
            self.draw_vfx_boxes(&ring_vfx, true);
        }
    }

    fn draw_rich_mesh(&self, mesh: &GpuRichMesh, model: Mat4, tint: Vec3, flash: Vec3, emissive_boost: f32) {
        unsafe {
            (self.gl.glUseProgram)(self.prog_rich_entity);
            (self.gl.glUniformMatrix4fv)(self.u_rich_model, 1, GL_FALSE, model.to_cols_array().as_ptr());
            (self.gl.glUniform3f)(self.u_rich_tint, tint.x, tint.y, tint.z);
            (self.gl.glUniform3f)(self.u_rich_flash, flash.x, flash.y, flash.z);
            (self.gl.glUniform1f)(self.u_rich_em_boost, emissive_boost);
            (self.gl.glBindVertexArray)(mesh.vao);
            glDrawElements(GL_TRIANGLES, mesh.index_count, GL_UNSIGNED_INT, std::ptr::null());
        }
    }
    pub fn draw_rubble(&self, draw: &ColorMeshDraw) {
        self.draw_entity_mesh(&self.rubble_mesh, draw);
    }
    pub fn draw_cube(&self, draw: &ColorMeshDraw) {
        self.draw_entity_mesh(&self.cube_mesh, draw);
    }

    /// Early-Z Brutalist Observation Bay foreground for Menu screens:
    /// Drawn BEFORE arena slabs into near depth range `[0.0, 0.05]` so GPU Early-Z discards
    /// occluded arena/sky fragments! Console LED diodes are batched into 1 instanced VFX draw!
    fn draw_bunker_deck_early_z(&mut self, cam_pos: Vec3, cam_fwd: Vec3, elapsed_s: f32) {
        let f = cam_fwd.normalized();
        let r = f.cross(Vec3::Y).normalized();
        let u = r.cross(f).normalized();
        let yaw = (-f.x).atan2(-f.z);
        let pitch = f.y.clamp(-0.98, 0.98).asin();
        let cam_rot = Quat::from_euler_yxz(yaw, pitch, 0.0);

        let to_world = |lx: f32, ly: f32, lz: f32| -> Vec3 {
            cam_pos + r * lx + u * ly + f * lz
        };

        // 1. Dark brutalist lower control desk console (writes depth early -> blocks lower arena overdraw!)
        let desk_rot = cam_rot.mul(Quat::from_euler_yxz(0.0, 0.28, 0.0));
        self.draw_entity_mesh(&self.console_mesh, &ColorMeshDraw {
            model: Mat4::from_trs(to_world(0.0, -1.16, 2.25), desk_rot, Vec3::new(0.92, 0.85, 0.82)),
            color: Vec3::new(0.035, 0.038, 0.044),
            emissive: Vec3::ZERO,
            metallic: 0.78,
        });

        // 2. Flanking concrete observation bay jamb pillars & ceiling soffit (blocks side/top overdraw!)
        for sx in [-3.40f32, 3.40f32] {
            self.draw_entity_mesh(&self.cube_mesh, &ColorMeshDraw {
                model: Mat4::from_trs(to_world(sx, 0.0, 2.55), cam_rot, Vec3::new(0.95, 4.4, 0.85)),
                color: Vec3::new(0.035, 0.038, 0.044),
                emissive: Vec3::ZERO,
                metallic: 0.35,
            });
        }
        self.draw_entity_mesh(&self.cube_mesh, &ColorMeshDraw {
            model: Mat4::from_trs(to_world(0.0, 2.08, 2.45), cam_rot, Vec3::new(8.2, 0.72, 1.25)),
            color: Vec3::new(0.03, 0.034, 0.04),
            emissive: Vec3::ZERO,
            metallic: 0.30,
        });

        // 3. Industrial observation window safety handrail spanning across the lower bay
        self.draw_entity_mesh(&self.cube_mesh, &ColorMeshDraw {
            model: Mat4::from_trs(to_world(0.0, -0.78, 2.70), cam_rot, Vec3::new(6.8, 0.036, 0.036)),
            color: Vec3::new(0.055, 0.06, 0.068),
            emissive: Vec3::ZERO,
            metallic: 0.82,
        });
        for px in [-2.6f32, -1.35, 0.0, 1.35, 2.6] {
            self.draw_entity_mesh(&self.cube_mesh, &ColorMeshDraw {
                model: Mat4::from_trs(to_world(px, -1.02, 2.70), cam_rot, Vec3::new(0.032, 0.48, 0.032)),
                color: Vec3::new(0.045, 0.05, 0.056),
                emissive: Vec3::ZERO,
                metallic: 0.75,
            });
        }

        // 4. Overhead circular bunker luminaire fixture
        self.draw_entity_mesh(&self.lamp_mesh, &ColorMeshDraw {
            model: Mat4::from_trs(to_world(0.0, 1.54, 2.65), cam_rot, Vec3::new(0.84, 0.84, 0.84)),
            color: Vec3::new(0.035, 0.04, 0.045),
            emissive: Vec3::ZERO,
            metallic: 0.88,
        });

        // 5. Twin dark industrial CRT telemetry monitors in upper-left bay corner
        let mon_specs = [
            (-2.46f32, 0.78f32, 2.85f32, 0.34f32),
            (-1.82f32, 0.73f32, 3.00f32, 0.24f32),
        ];
        for &(mx, my, mz, turn) in &mon_specs {
            let mrot = cam_rot.mul(Quat::from_euler_yxz(std::f32::consts::PI + turn, -0.08, 0.0));
            self.draw_entity_mesh(&self.monitor_mesh, &ColorMeshDraw {
                model: Mat4::from_trs(to_world(mx, my, mz), mrot, Vec3::new(0.56, 0.50, 0.52)),
                color: Vec3::new(0.04, 0.045, 0.05),
                emissive: Vec3::ZERO,
                metallic: 0.55,
            });
        }

        // 6. Batch ALL 16 console LED diodes + overhead luminaire core + 2 CRT screens into ONE instanced VFX draw!
        let mut deck_emissives = Vec::with_capacity(20);
        let diodes: [(f32, f32, f32, [f32; 3], f32); 16] = [
            (-1.85, -1.04, 2.02, [1.5, 0.92, 0.18], 0.08),
            (-1.52, -1.02, 2.06, [1.5, 0.24, 0.10], 0.06),
            (-1.18, -1.04, 2.00, [1.4, 0.95, 0.25], 0.09),
            (-0.84, -1.06, 1.96, [0.20, 1.15, 1.50], 0.07),
            (-0.56, -1.01, 2.08, [1.45, 0.92, 0.20], 0.08),
            (-0.32, -1.05, 1.98, [1.50, 0.22, 0.09], 0.055),
            (-0.10, -1.02, 2.05, [1.45, 0.96, 0.24], 0.065),
            (0.12, -1.03, 2.04, [0.22, 1.22, 1.55], 0.08),
            (0.36, -1.06, 1.96, [1.50, 0.92, 0.20], 0.075),
            (0.62, -1.02, 2.06, [1.50, 0.25, 0.09], 0.06),
            (0.88, -1.04, 2.01, [1.40, 0.98, 0.26], 0.085),
            (1.16, -1.02, 2.06, [0.20, 1.15, 1.50], 0.07),
            (1.44, -1.05, 1.98, [1.50, 0.90, 0.18], 0.08),
            (1.74, -1.02, 2.06, [1.50, 0.25, 0.10], 0.065),
            (1.98, -1.04, 2.01, [1.45, 0.92, 0.22], 0.075),
            (-0.98, -1.01, 2.08, [1.40, 0.92, 0.24], 0.055),
        ];
        for (i, &(dx, dy, dz, em, sz)) in diodes.iter().enumerate() {
            let blink = 0.65 + 0.35 * (elapsed_s * (1.7 + (i as f32 * 0.43)) + i as f32).sin();
            deck_emissives.push(VfxBox {
                pos: to_world(dx, dy, dz),
                rot: desk_rot,
                scale: Vec3::new(sz, 0.028, 0.028),
                color: [em[0] * blink, em[1] * blink, em[2] * blink, 1.0],
            });
        }
        let lamp_pulse = 1.0 + 0.03 * (elapsed_s * 7.3).sin();
        deck_emissives.push(VfxBox {
            pos: to_world(0.0, 1.46, 2.65),
            rot: cam_rot,
            scale: Vec3::new(0.92, 0.08, 0.62),
            color: [2.8 * lamp_pulse, 2.4 * lamp_pulse, 1.8 * lamp_pulse, 1.0],
        });
        for (mi, &(mx, my, mz, turn)) in mon_specs.iter().enumerate() {
            let mrot = cam_rot.mul(Quat::from_euler_yxz(std::f32::consts::PI + turn, -0.08, 0.0));
            let flicker = 0.82 + 0.10 * (elapsed_s * 21.0 + mi as f32 * 3.1).sin()
                + 0.08 * (elapsed_s * 47.0 + mi as f32).cos();
            deck_emissives.push(VfxBox {
                pos: to_world(mx + 0.04, my, mz - 0.13),
                rot: mrot,
                scale: Vec3::new(0.41, 0.26, 0.03),
                color: [0.12 * flicker, 0.15 * flicker, 0.17 * flicker, 1.0],
            });
        }
        self.draw_vfx_boxes(&deck_emissives, false);
    }

    fn draw_entity_mesh(&self, mesh: &GpuMesh, draw: &ColorMeshDraw) {
        unsafe {
            (self.gl.glUseProgram)(self.prog_entity);
            (self.gl.glUniformMatrix4fv)(self.u_ent_model, 1, GL_FALSE, draw.model.to_cols_array().as_ptr());
            (self.gl.glUniform3f)(self.u_ent_color, draw.color.x, draw.color.y, draw.color.z);
            (self.gl.glUniform3f)(self.u_ent_emissive, draw.emissive.x, draw.emissive.y, draw.emissive.z);
            (self.gl.glUniform1f)(self.u_ent_metallic, draw.metallic);
            (self.gl.glBindVertexArray)(mesh.vao);
            glDrawElements(GL_TRIANGLES, mesh.index_count, GL_UNSIGNED_SHORT, std::ptr::null());
        }
    }

    /// Draws the first-person articulated 3-part Revolver (Receiver + Hinged Top-Break Barrel + Swapping 6-Shot Cylinder)
    /// AND the sculpted mechanical Left Parry Arm / Brutalist Hydraulic Gauntlet during Parry, Reload, and Ground Slam!
    #[allow(clippy::too_many_arguments)]
    pub fn draw_view_revolver(
        &mut self,
        cam_pos: Vec3,
        yaw: f32,
        pitch: f32,
        roll: f32,
        sway_x: f32,
        sway_y: f32,
        recoil: f32,
        heat: f32,
        cyl_angle: f32,
        reload_p: f32,
        parry_t: f32,
        parry_success: f32,
        slamming: bool,
        slam_impact: f32,
    ) {
        let cam_rot = Quat::from_euler_yxz(yaw, pitch, roll);

        // Smooth barrel-break open curve over reload_p (0.0 -> 1.0)
        let rp = reload_p.clamp(0.0, 1.0);
        let open_t = if rp <= 0.001 {
            0.0
        } else if rp < 0.22 {
            let u = rp / 0.22;
            u * u * (3.0 - 2.0 * u)
        } else if rp < 0.78 {
            1.0
        } else {
            let u = ((rp - 0.78) / 0.16).clamp(0.0, 1.0);
            1.0 - u * u * (3.0 - 2.0 * u)
        };
        let lock_snap = if rp > 0.84 && rp < 0.98 {
            (((rp - 0.84) / 0.14) * std::f32::consts::PI).sin()
        } else {
            0.0
        };

        let parry_arc = if parry_t > 0.001 {
            // Sharp snap up into deflect pose, holds briefly, sweeps cleanly out
            let s = 1.0 - parry_t; // 0 -> 1
            if s < 0.22 {
                let u = s / 0.22;
                1.0 - (1.0 - u) * (1.0 - u)
            } else if s < 0.62 {
                1.0
            } else {
                let u = ((s - 0.62) / 0.38).clamp(0.0, 1.0);
                1.0 - u * u
            }
        } else {
            0.0
        };

        let slam_drop = if slamming { 0.08 } else { slam_impact * 0.14 };
        let local_offset = Vec3::new(
            0.24 + sway_x - open_t * 0.07 + parry_arc * 0.08,
            -0.21 + sway_y + open_t * 0.035 - parry_arc * 0.14 - slam_drop + lock_snap * 0.025,
            -0.44 + recoil * 0.09 - open_t * 0.02,
        );
        let gun_local_rot = Quat::from_euler_yxz(
            0.52 * open_t - parry_arc * 0.16,
            recoil * 0.44 + open_t * 0.16 + lock_snap * 0.18 - slam_drop * 1.4,
            0.34 * open_t - parry_arc * 0.24,
        );
        let world_pos = cam_pos + cam_rot.rotate(local_offset);
        let world_rot = cam_rot.mul(gun_local_rot);

        unsafe { glClear(GL_DEPTH_BUFFER_BIT); }

        // 1. Articulated 3-part rich PBR Revolver (Receiver + Hinged Top-Break Barrel + Swapping Cylinder!)
        self.draw_articulated_revolver(
            world_pos,
            world_rot,
            Vec3::ONE,
            cyl_angle,
            rp,
            heat,
            0.0,
            Vec3::ONE,
            0.0,
        );

        // 2. Sculpted First-Person Left Mechanical Arm & Brutalist Hydraulic Parry Gauntlet!
        // Visible during: (A) Parry Sweep (RMB), (B) Reload Fresh-Cylinder Insertion, (C) Ground Slam Dive/Impact!
        let reload_hand = if rp > 0.44 && rp < 0.84 {
            (((rp - 0.44) / 0.40) * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        let slam_hand = if slamming { 1.0 } else { slam_impact };

        if parry_arc > 0.01 || reload_hand > 0.01 || slam_hand > 0.01 {
            let (elbow_local, fa_rot_local, arm_scale, em_boost) = if parry_arc >= reload_hand && parry_arc >= slam_hand {
                // HEROIC DIAGONAL PARRY GAUNTLET SWEEP framed cleanly in left-center viewport (zero near-plane clip!)
                let sweep = 1.0 - parry_t; // 0 -> 1
                let swing_x = -0.36 + parry_arc * 0.10 + (sweep * 0.30).min(0.08) * parry_arc;
                let swing_y = -0.36 + parry_arc * 0.17;
                let swing_z = -0.26 - parry_arc * 0.12;
                let rot_l = Quat::from_euler_yxz(
                    0.26 - parry_arc * 0.62 - parry_success * 0.10,
                    1.28 + parry_arc * 0.12,
                    0.18 + parry_arc * 0.56,
                );
                (
                    Vec3::new(swing_x, swing_y, swing_z),
                    rot_l,
                    Vec3::splat(0.58),
                    1.05 + parry_arc * 0.65 + parry_success * 1.4,
                )
            } else if reload_hand >= slam_hand {
                // LEFT HAND REACHES FROM LOWER-LEFT TO FEED FRESH CYLINDER (keeps open barrel & brass drum unobstructed!)
                let ex = -0.38 + reload_hand * 0.16;
                let ey = -0.44 + reload_hand * 0.16;
                let ez = -0.30 - reload_hand * 0.06;
                let rot_l = Quat::from_euler_yxz(-0.52 * reload_hand, 1.24, 0.28 * reload_hand);
                (Vec3::new(ex, ey, ez), rot_l, Vec3::splat(0.48), 1.0 + reload_hand * 0.45)
            } else {
                // GROUND SLAM METEOR GAUNTLET (charged high during dive -> smashes downward on impact!)
                let impact_dip = slam_impact * 0.22;
                let ex = -0.30 + slam_hand * 0.06;
                let ey = -0.18 - impact_dip;
                let ez = -0.28 - slam_hand * 0.08;
                let rot_l = Quat::from_euler_yxz(-0.22, 1.40 - impact_dip * 2.0, 0.28);
                (Vec3::new(ex, ey, ez), rot_l, Vec3::splat(0.58), 1.15 + slam_hand * 1.1)
            };

            let elbow_world = cam_pos + cam_rot.rotate(elbow_local);
            let fa_world_rot = cam_rot.mul(fa_rot_local);

            // Attach upper arm smoothly behind elbow extending back toward left shoulder off-screen
            let ua_rot = cam_rot.mul(Quat::from_euler_yxz(0.18, 0.92, -0.20));
            let ua_pos = elbow_world - ua_rot.rotate(Vec3::new(0.0, -0.32 * arm_scale.y, 0.0));
            self.draw_rich_mesh(
                &self.player_rig.left_upper_arm,
                Mat4::from_trs(ua_pos, ua_rot, arm_scale),
                Vec3::ONE,
                Vec3::ZERO,
                em_boost * 0.75,
            );

            // Draw the massive chamfered brutalist ceramic-titanium Parry Gauntlet!
            let p_flash = if parry_success > 0.05 {
                Vec3::new(0.06, 0.36, 0.48) * (parry_success * 0.45)
            } else {
                Vec3::ZERO
            };
            self.draw_rich_mesh(
                &self.player_rig.left_forearm_gauntlet,
                Mat4::from_trs(elbow_world, fa_world_rot, arm_scale),
                Vec3::ONE,
                p_flash,
                em_boost,
            );

            // On iconic Parry Impact: crisp electric-cyan hollow energy ring off the gauntlet knuckles (zero whiteout!)
            if parry_success > 0.05 {
                let shield_pos = elbow_world + fa_world_rot.rotate(Vec3::new(0.03, -0.28 * arm_scale.y, -0.15 * arm_scale.z));
                let rad = 0.075 + (1.0 - parry_success) * 0.14;
                let mut ring = Vec::with_capacity(12);
                let segs = 8;
                let seg_len = (std::f32::consts::TAU * rad) / segs as f32 * 0.85;
                for si in 0..segs {
                    let a = (si as f32 / segs as f32) * std::f32::consts::TAU + parry_success * 2.2;
                    let off = cam_rot.rotate(Vec3::new(a.cos() * rad, a.sin() * rad, 0.0));
                    ring.push(VfxBox {
                        pos: shield_pos + off,
                        rot: cam_rot.mul(Quat::from_axis_angle(Vec3::Z, a)),
                        scale: Vec3::new(0.008, seg_len, 0.008),
                        color: [0.22, 0.94, 1.0, parry_success * 0.72],
                    });
                }
                self.draw_vfx_boxes(&ring, true);
            }
        }
    }

    /// Shared first-person Left Mechanical Parry Arm + Cyan Parry Ring helper reused by Deagle, Scythe, and Boomerang!
    #[allow(clippy::too_many_arguments)]
    fn draw_fp_parry_arm_only(
        &mut self,
        cam_pos: Vec3,
        cam_rot: Quat,
        parry_t: f32,
        parry_success: f32,
        reload_hand: f32,
        slamming: bool,
        slam_impact: f32,
    ) {
        let parry_arc = if parry_t > 0.001 {
            let s = 1.0 - parry_t;
            if s < 0.22 {
                let u = s / 0.22;
                1.0 - (1.0 - u) * (1.0 - u)
            } else if s < 0.62 {
                1.0
            } else {
                let u = ((s - 0.62) / 0.38).clamp(0.0, 1.0);
                1.0 - u * u
            }
        } else {
            0.0
        };
        let slam_hand = if slamming { 1.0 } else { slam_impact };
        if parry_arc <= 0.01 && reload_hand <= 0.01 && slam_hand <= 0.01 {
            return;
        }
        let (elbow_local, fa_rot_local, arm_scale, em_boost) = if parry_arc >= reload_hand && parry_arc >= slam_hand {
            let sweep = 1.0 - parry_t;
            let swing_x = -0.36 + parry_arc * 0.10 + (sweep * 0.30).min(0.08) * parry_arc;
            let swing_y = -0.36 + parry_arc * 0.17;
            let swing_z = -0.26 - parry_arc * 0.12;
            let rot_l = Quat::from_euler_yxz(0.26 - parry_arc * 0.62 - parry_success * 0.10, 1.28 + parry_arc * 0.12, 0.18 + parry_arc * 0.56);
            (Vec3::new(swing_x, swing_y, swing_z), rot_l, Vec3::splat(0.58), 1.05 + parry_arc * 0.65 + parry_success * 1.4)
        } else if reload_hand >= slam_hand {
            let ex = -0.38 + reload_hand * 0.16;
            let ey = -0.44 + reload_hand * 0.16;
            let ez = -0.30 - reload_hand * 0.06;
            let rot_l = Quat::from_euler_yxz(-0.52 * reload_hand, 1.24, 0.28 * reload_hand);
            (Vec3::new(ex, ey, ez), rot_l, Vec3::splat(0.48), 1.0 + reload_hand * 0.45)
        } else {
            let impact_dip = slam_impact * 0.22;
            let ex = -0.30 + slam_hand * 0.06;
            let ey = -0.18 - impact_dip;
            let ez = -0.28 - slam_hand * 0.08;
            let rot_l = Quat::from_euler_yxz(-0.22, 1.40 - impact_dip * 2.0, 0.28);
            (Vec3::new(ex, ey, ez), rot_l, Vec3::splat(0.58), 1.15 + slam_hand * 1.1)
        };
        let elbow_world = cam_pos + cam_rot.rotate(elbow_local);
        let fa_world_rot = cam_rot.mul(fa_rot_local);
        let ua_rot = cam_rot.mul(Quat::from_euler_yxz(0.18, 0.92, -0.20));
        let ua_pos = elbow_world - ua_rot.rotate(Vec3::new(0.0, -0.32 * arm_scale.y, 0.0));
        self.draw_rich_mesh(&self.player_rig.left_upper_arm, Mat4::from_trs(ua_pos, ua_rot, arm_scale), Vec3::ONE, Vec3::ZERO, em_boost * 0.75);
        let p_flash = if parry_success > 0.05 { Vec3::new(0.06, 0.36, 0.48) * (parry_success * 0.45) } else { Vec3::ZERO };
        self.draw_rich_mesh(&self.player_rig.left_forearm_gauntlet, Mat4::from_trs(elbow_world, fa_world_rot, arm_scale), Vec3::ONE, p_flash, em_boost);

        // Full electric-cyan Parry Impact Ring off the gauntlet knuckles for ALL 4 weapons!
        if parry_success > 0.05 {
            let shield_pos = elbow_world + fa_world_rot.rotate(Vec3::new(0.03, -0.28 * arm_scale.y, -0.15 * arm_scale.z));
            let rad = 0.075 + (1.0 - parry_success) * 0.14;
            let mut ring = Vec::with_capacity(8);
            let segs = 8;
            let seg_len = (std::f32::consts::TAU * rad) / segs as f32 * 0.85;
            for si in 0..segs {
                let a = (si as f32 / segs as f32) * std::f32::consts::TAU + parry_success * 2.2;
                let off = cam_rot.rotate(Vec3::new(a.cos() * rad, a.sin() * rad, 0.0));
                ring.push(VfxBox {
                    pos: shield_pos + off,
                    rot: cam_rot.mul(Quat::from_axis_angle(Vec3::Z, a)),
                    scale: Vec3::new(0.008, seg_len, 0.008),
                    color: [0.22, 0.94, 1.0, parry_success * 0.72],
                });
            }
            self.draw_vfx_boxes(&ring, true);
        }
    }

    /// First-person viewmodel for **Weapon 2: Ricochet Deagle** + Left Parry Gauntlet.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_view_deagle(
        &mut self,
        cam_pos: Vec3,
        yaw: f32,
        pitch: f32,
        roll: f32,
        sway_x: f32,
        sway_y: f32,
        recoil: f32,
        slide_kick: f32,
        reload_p: f32,
        parry_t: f32,
        parry_success: f32,
        slamming: bool,
        slam_impact: f32,
    ) {
        let cam_rot = Quat::from_euler_yxz(yaw, pitch, roll);
        let rp = reload_p.clamp(0.0, 1.0);
        let tilt = if rp > 0.01 { (rp * std::f32::consts::PI).sin() } else { 0.0 };
        let parry_arc = if parry_t > 0.001 {
            let s = 1.0 - parry_t;
            if s < 0.22 { 1.0 - (1.0 - s / 0.22).powi(2) } else if s < 0.62 { 1.0 } else { 1.0 - ((s - 0.62) / 0.38).clamp(0.0, 1.0).powi(2) }
        } else {
            0.0
        };
        let slam_drop = if slamming { 0.08 } else { slam_impact * 0.14 };

        let local_offset = Vec3::new(
            0.23 + sway_x - tilt * 0.06 + parry_arc * 0.08,
            -0.20 + sway_y + tilt * 0.04 - parry_arc * 0.14 - slam_drop,
            -0.43 + recoil * 0.075,
        );
        let gun_rot = Quat::from_euler_yxz(
            0.46 * tilt - parry_arc * 0.14,
            recoil * 0.36 + tilt * 0.22 - slam_drop * 1.4,
            0.42 * tilt - parry_arc * 0.20,
        );
        unsafe { glClear(GL_DEPTH_BUFFER_BIT); }
        self.draw_articulated_deagle(
            cam_pos + cam_rot.rotate(local_offset),
            cam_rot.mul(gun_rot),
            Vec3::splat(1.06),
            slide_kick,
            rp,
            0.0,
            Vec3::ONE,
            0.0,
        );
        let reload_hand = if rp > 0.35 && rp < 0.80 {
            (((rp - 0.35) / 0.45) * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        self.draw_fp_parry_arm_only(cam_pos, cam_rot, parry_t, parry_success, reload_hand, slamming, slam_impact);
    }

    /// First-person viewmodel for **Weapon 3: Crimson-Edge Brutalist Reaper Scythe** + Right Armored Hand + Left Parry Gauntlet.
    /// Features 3-hit forward-dash combo choreography (Diagonal Cleave -> Low Reverse Sweep -> Overhead Crescent Slam)!
    #[allow(clippy::too_many_arguments)]
    pub fn draw_view_scythe(
        &mut self,
        cam_pos: Vec3,
        yaw: f32,
        pitch: f32,
        roll: f32,
        sway_x: f32,
        sway_y: f32,
        held: bool,
        swing_anim: f32,
        combo_step: u8,
        dash_t: f32,
        parry_t: f32,
        parry_success: f32,
        slamming: bool,
        slam_impact: f32,
    ) {
        let cam_rot = Quat::from_euler_yxz(yaw, pitch, roll);
        unsafe { glClear(GL_DEPTH_BUFFER_BIT); }

        if held {
            // 3-Hit Combo choreography inspired by high-speed scythe combat animation!
            let s = if swing_anim > 0.001 { (1.0 - swing_anim).clamp(0.0, 1.0) } else { 0.0 };
            let parry_drop = if parry_t > 0.001 { (parry_t * std::f32::consts::PI).sin() * 0.22 } else { 0.0 };
            let slam_drop = if slamming { 0.09 } else { slam_impact * 0.14 };
            let dash_lunge = (dash_t / 0.16).clamp(0.0, 1.0);

            // Base aggressive right-hand combat stance: framed cleanly along right edge so sightline stays open!
            let (mut lx, mut ly, mut lz) = (
                0.45 + sway_x + parry_drop * 0.55,
                -0.38 + sway_y - parry_drop - slam_drop,
                -0.62 - dash_lunge * 0.10,
            );
            let (mut ry, mut rp, mut rr) = (
                0.46 - parry_drop * 0.4,
                0.14 - dash_lunge * 0.12,
                0.28 - parry_drop * 0.5,
            );
            let mut em_boost = 1.25 + dash_lunge * 0.65;

            if swing_anim > 0.001 {
                match combo_step % 3 {
                    0 => {
                        // COMBO 1: Forward Dash + Violent Upper-Right -> Lower-Left Diagonal Reaper Cleave!
                        if s < 0.18 {
                            let u = s / 0.18;
                            lx += u * 0.16;
                            ly += u * 0.18;
                            lz += u * 0.06;
                            ry -= u * 0.55;
                            rp += u * 0.42;
                            rr -= u * 0.45;
                        } else if s < 0.52 {
                            let u = (s - 0.18) / 0.34;
                            let e = u * u * (3.0 - 2.0 * u);
                            lx += 0.16 - e * 0.86;
                            ly += 0.18 - e * 0.36;
                            lz += 0.06 - e * 0.30;
                            ry += -0.55 + e * 1.95;
                            rp += 0.42 - e * 1.15;
                            rr += -0.45 + e * 1.65;
                            em_boost += 1.4;
                        } else {
                            let u = (s - 0.52) / 0.48;
                            let r_inv = 1.0 - u * u;
                            lx -= 0.70 * r_inv;
                            ly -= 0.18 * r_inv;
                            lz -= 0.24 * r_inv;
                            ry += 1.40 * r_inv;
                            rp -= 0.73 * r_inv;
                            rr += 1.20 * r_inv;
                            em_boost += 0.8 * r_inv;
                        }
                    }
                    1 => {
                        // COMBO 2: Forward Dash + Low Reverse Horizontal Crescent Whirl (Left -> Right)!
                        if s < 0.18 {
                            let u = s / 0.18;
                            lx -= u * 0.58;
                            ly -= u * 0.14;
                            ry += u * 1.15;
                            rp -= u * 0.35;
                            rr += u * 1.05;
                        } else if s < 0.54 {
                            let u = (s - 0.18) / 0.36;
                            let e = u * u * (3.0 - 2.0 * u);
                            lx += -0.58 + e * 0.94;
                            ly += -0.14 + (e * std::f32::consts::PI).sin() * 0.16;
                            lz -= (e * std::f32::consts::PI).sin() * 0.26;
                            ry += 1.15 - e * 2.35;
                            rp += -0.35 + e * 0.55;
                            rr += 1.05 - e * 2.15;
                            em_boost += 1.5;
                        } else {
                            let u = (s - 0.54) / 0.46;
                            let r_inv = 1.0 - u * u;
                            lx += 0.36 * r_inv;
                            ry -= 1.20 * r_inv;
                            rp += 0.20 * r_inv;
                            rr -= 1.10 * r_inv;
                            em_boost += 0.8 * r_inv;
                        }
                    }
                    _ => {
                        // COMBO 3: Overhead Rising Windup -> Brutal Downward Crescent Finisher Slam!
                        if s < 0.24 {
                            let u = s / 0.24;
                            let e = 1.0 - (1.0 - u) * (1.0 - u);
                            lx -= e * 0.24;
                            ly += e * 0.34;
                            lz += e * 0.08;
                            ry -= e * 0.42;
                            rp += e * 0.82;
                            rr -= e * 0.32;
                            em_boost += 1.0 * e;
                        } else if s < 0.56 {
                            let u = (s - 0.24) / 0.32;
                            let e = u * u * (3.0 - 2.0 * u);
                            lx += -0.24 - e * 0.16;
                            ly += 0.34 - e * 0.72;
                            lz += 0.08 - e * 0.34;
                            ry += -0.42 + e * 0.58;
                            rp += 0.82 - e * 2.05;
                            rr += -0.32 + e * 0.52;
                            em_boost += 1.9;
                        } else {
                            let u = (s - 0.56) / 0.44;
                            let r_inv = 1.0 - u * u;
                            lx -= 0.40 * r_inv;
                            ly -= 0.38 * r_inv;
                            lz -= 0.26 * r_inv;
                            ry += 0.16 * r_inv;
                            rp -= 1.23 * r_inv;
                            rr += 0.20 * r_inv;
                            em_boost += 1.0 * r_inv;
                        }
                    }
                }
            }

            let scythe_scale = 0.58f32;
            let scythe_pos = cam_pos + cam_rot.rotate(Vec3::new(lx, ly, lz));
            let scythe_rot = cam_rot.mul(Quat::from_euler_yxz(ry, rp, rr));
            self.draw_rich_mesh(
                &self.weapons.scythe,
                Mat4::from_trs(scythe_pos, scythe_rot, Vec3::splat(scythe_scale)),
                Vec3::ONE,
                Vec3::ZERO,
                em_boost,
            );

            // Inverse-attached armored right exo-forearm + upper arm locked onto the crimson wrapped grip!
            // Forearm mesh extends from elbow (0,0,0) along local -Y to fist (0,-0.34,0).
            let arm_scale = 0.54f32;
            let grip_world = scythe_pos + scythe_rot.rotate(Vec3::new(0.0, -0.14 * scythe_scale, 0.0));
            let hand_rot = scythe_rot.mul(Quat::from_euler_yxz(0.26, 2.12, -0.22));
            let elbow_world = grip_world - hand_rot.rotate(Vec3::new(0.0, -0.32 * arm_scale, 0.0));
            let ua_rot = cam_rot.mul(Quat::from_euler_yxz(-0.24, 1.05, 0.24));
            let ua_pos = elbow_world - ua_rot.rotate(Vec3::new(0.0, -0.30 * arm_scale, 0.0));
            self.draw_rich_mesh(
                &self.player_rig.right_upper_arm,
                Mat4::from_trs(ua_pos, ua_rot, Vec3::splat(arm_scale)),
                Vec3::ONE,
                Vec3::ZERO,
                0.90,
            );
            self.draw_rich_mesh(
                &self.player_rig.right_forearm_hand,
                Mat4::from_trs(elbow_world, hand_rot, Vec3::splat(arm_scale)),
                Vec3::ONE,
                Vec3::ZERO,
                1.05,
            );
        }
        self.draw_fp_parry_arm_only(cam_pos, cam_rot, parry_t, parry_success, 0.0, slamming, slam_impact);
    }

    /// First-person viewmodel for **Weapon 4: Edged Boomerang** + Left Parry Gauntlet.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_view_boomerang(
        &mut self,
        cam_pos: Vec3,
        yaw: f32,
        pitch: f32,
        roll: f32,
        sway_x: f32,
        sway_y: f32,
        has_in_hand: bool,
        throw_anim: f32,
        catch_anim: f32,
        parry_t: f32,
        parry_success: f32,
        slamming: bool,
        slam_impact: f32,
    ) {
        let cam_rot = Quat::from_euler_yxz(yaw, pitch, roll);
        unsafe { glClear(GL_DEPTH_BUFFER_BIT); }

        if has_in_hand {
            let whip = (throw_anim * std::f32::consts::PI).sin();
            let catch_pop = (catch_anim * std::f32::consts::PI).sin();
            let parry_drop = (parry_t * std::f32::consts::PI).sin() * 0.14;
            let slam_drop = if slamming { 0.08 } else { slam_impact * 0.14 };

            let local_pos = Vec3::new(
                0.34 + sway_x - whip * 0.22 + catch_pop * 0.03 + parry_drop * 0.5,
                -0.23 + sway_y + catch_pop * 0.05 - parry_drop - slam_drop,
                -0.54 - whip * 0.18 + catch_pop * 0.06,
            );
            // Clean 3/4 showcase tilt in lower-right viewport: red wrapped grip + both curved chrome blades pop clearly!
            let local_rot = Quat::from_euler_yxz(
                1.08 + whip * 1.45 - catch_pop * 0.35,
                0.82 - whip * 0.35,
                -0.28 + whip * 0.55 + catch_pop * 0.22,
            );
            self.draw_rich_mesh(
                &self.weapons.boomerang,
                Mat4::from_trs(cam_pos + cam_rot.rotate(local_pos), cam_rot.mul(local_rot), Vec3::splat(0.56)),
                Vec3::ONE,
                Vec3::ZERO,
                1.15 + catch_pop * 0.5,
            );
        }
        self.draw_fp_parry_arm_only(cam_pos, cam_rot, parry_t, parry_success, 0.0, slamming, slam_impact);
    }

    /// Instanced VFX boxes: draws ALL boxes in a single `glDrawElementsInstanced` draw call (1 normal + 1 additive)!
    pub fn draw_vfx_boxes(&mut self, boxes: &[VfxBox], additive: bool) {
        if boxes.is_empty() {
            return;
        }
        let count = boxes.len().min(MAX_VFX_INSTANCES);
        self.vfx_insts.clear();
        for b in &boxes[..count] {
            self.vfx_insts.push(VfxInstance {
                model: Mat4::from_trs(b.pos, b.rot, b.scale),
                color: b.color,
            });
        }
        self.last_vfx_draws += 1;
        unsafe {
            glEnable(GL_BLEND);
            if additive {
                glBlendFunc(GL_SRC_ALPHA, GL_ONE);
            } else {
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            }
            glDepthMask(GL_FALSE);
            (self.gl.glUseProgram)(self.prog_vfx);
            (self.gl.glBindVertexArray)(self.vfx_vao);
            (self.gl.glBindBuffer)(GL_ARRAY_BUFFER, self.vfx_inst_vbo);
            (self.gl.glBufferSubData)(
                GL_ARRAY_BUFFER,
                0,
                (count * std::mem::size_of::<VfxInstance>()) as isize,
                self.vfx_insts.as_ptr() as *const c_void,
            );
            (self.gl.glDrawElementsInstanced)(
                GL_TRIANGLES,
                self.cube_mesh.index_count,
                GL_UNSIGNED_SHORT,
                std::ptr::null(),
                count as i32,
            );
            glDepthMask(GL_TRUE);
            glDisable(GL_BLEND);
        }
    }

    /// Pass 3 & 4: Preset-aware HDR Bloom (OFF on Low, 1-pass on Med/Menu, 2-pass on High) -> Filmic Composite!
    pub fn finish_scene_and_postprocess(&mut self, post: &PostParams) {
        let bw = self.post.bloom_w;
        let bh = self.post.bloom_h;
        let max_passes = self.preset.bloom_passes();
        let active_bloom_passes = if post.bloom_strength > 0.005 && max_passes > 0 {
            if post.menu_optics > 0.5 { max_passes.min(1) } else { max_passes }
        } else {
            0
        };
        let eff_bloom = if active_bloom_passes > 0 { post.bloom_strength } else { 0.0 };
        let eff_ca = if self.preset == GraphicsPreset::Low { 0.0 } else { post.chromatic_aberration };
        let eff_grain = if self.preset == GraphicsPreset::Low { 0.0 } else { post.film_grain };
        let eff_scan = if self.preset == GraphicsPreset::Low { 0.0 } else { post.scanlines };

        unsafe {
            glDepthRange(0.0, 1.0);
            glDisable(GL_DEPTH_TEST);
            glDisable(GL_CULL_FACE);
            glDisable(GL_BLEND);
            (self.gl.glBindVertexArray)(self.sky_vao);

            if active_bloom_passes > 0 {
                // 3a. Bright pass extract -> bloom_fbo[0]
                (self.gl.glBindFramebuffer)(GL_FRAMEBUFFER, self.post.bloom_fbo[0]);
                glDrawBuffer(GL_COLOR_ATTACHMENT0);
                glViewport(0, 0, bw as i32, bh as i32);
                (self.gl.glUseProgram)(self.prog_bloom_extract);
                (self.gl.glActiveTexture)(GL_TEXTURE0);
                glBindTexture(GL_TEXTURE_2D, self.post.scene_tex);
                glDrawArrays(GL_TRIANGLES, 0, 3);

                // 3b. Separable Gaussian blur (1 pass on Med/Menu, 2 passes on High)
                (self.gl.glUseProgram)(self.prog_bloom_blur);
                for pass in 0..active_bloom_passes {
                    let spread = if pass == 0 { 1.15f32 } else { 2.25f32 };
                    (self.gl.glBindFramebuffer)(GL_FRAMEBUFFER, self.post.bloom_fbo[1]);
                    glDrawBuffer(GL_COLOR_ATTACHMENT0);
                    glBindTexture(GL_TEXTURE_2D, self.post.bloom_tex[0]);
                    (self.gl.glUniform2f)(self.u_blur_dir, spread / bw as f32, 0.0);
                    glDrawArrays(GL_TRIANGLES, 0, 3);

                    (self.gl.glBindFramebuffer)(GL_FRAMEBUFFER, self.post.bloom_fbo[0]);
                    glDrawBuffer(GL_COLOR_ATTACHMENT0);
                    glBindTexture(GL_TEXTURE_2D, self.post.bloom_tex[1]);
                    (self.gl.glUniform2f)(self.u_blur_dir, 0.0, spread / bh as f32);
                    glDrawArrays(GL_TRIANGLES, 0, 3);
                }
            }

            // Pass 4: Final Filmic Composite -> Default Backbuffer (FBO 0)
            (self.gl.glBindFramebuffer)(GL_FRAMEBUFFER, 0);
            glDrawBuffer(GL_BACK_BUF);
            glViewport(0, 0, self.w as i32, self.h as i32);
            (self.gl.glUseProgram)(self.prog_post);
            (self.gl.glActiveTexture)(GL_TEXTURE0);
            glBindTexture(GL_TEXTURE_2D, self.post.scene_tex);
            (self.gl.glActiveTexture)(GL_TEXTURE1);
            glBindTexture(GL_TEXTURE_2D, self.post.bloom_tex[0]);

            (self.gl.glUniform4f)(
                self.u_post_params0,
                post.exposure,
                eff_bloom,
                eff_ca,
                post.vignette,
            );
            (self.gl.glUniform4f)(
                self.u_post_params1,
                eff_grain,
                eff_scan,
                post.elapsed_s,
                post.menu_optics,
            );
            (self.gl.glUniform4f)(
                self.u_post_params2,
                post.bullet_time,
                post.hurt_flash,
                self.w as f32 / self.h.max(1) as f32,
                0.0,
            );
            glDrawArrays(GL_TRIANGLES, 0, 3);

            glEnable(GL_CULL_FACE);
            glEnable(GL_DEPTH_TEST);
        }
    }

    // =========================================================================
    // NEXT-GEN OPTICAL HUD & HIGH-RES SDF TYPOGRAPHY PRIMITIVES
    // =========================================================================

    pub fn hud_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.hud_quad(x, y, w, h, color, color, color, color);
    }

    pub fn hud_rect_grad_h(&mut self, x: f32, y: f32, w: f32, h: f32, left: [f32; 4], right: [f32; 4]) {
        self.hud_quad(x, y, w, h, left, right, right, left);
    }

    pub fn hud_rect_grad_v(&mut self, x: f32, y: f32, w: f32, h: f32, top: [f32; 4], bot: [f32; 4]) {
        self.hud_quad(x, y, w, h, top, top, bot, bot);
    }

    fn hud_quad(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        c_tl: [f32; 4],
        c_tr: [f32; 4],
        c_br: [f32; 4],
        c_bl: [f32; 4],
    ) {
        if self.hud_verts.len() + 6 > MAX_HUD_VERTS { return; }
        let x2 = x + w;
        let y2 = y + h;
        let solid = [0.0, 0.0];
        self.hud_verts.push(HudVert { pos: [x, y], uv: [0.0, 0.0], color: c_tl, sdf: solid });
        self.hud_verts.push(HudVert { pos: [x2, y], uv: [1.0, 0.0], color: c_tr, sdf: solid });
        self.hud_verts.push(HudVert { pos: [x2, y2], uv: [1.0, 1.0], color: c_br, sdf: solid });
        self.hud_verts.push(HudVert { pos: [x, y], uv: [0.0, 0.0], color: c_tl, sdf: solid });
        self.hud_verts.push(HudVert { pos: [x2, y2], uv: [1.0, 1.0], color: c_br, sdf: solid });
        self.hud_verts.push(HudVert { pos: [x, y2], uv: [0.0, 1.0], color: c_bl, sdf: solid });
    }

    /// Razor-thin horizontal optical calibration line with subtle warm/cool chromatic dispersion fringe.
    pub fn hud_chromatic_line_h(&mut self, x: f32, y: f32, w: f32, alpha: f32) {
        let mid = w * 0.5;
        let zero = [1.0, 0.96, 0.90, 0.0];
        let core = [0.95, 0.93, 0.88, alpha];
        let warm = [0.98, 0.42, 0.24, alpha * 0.32];
        let cool = [0.20, 0.82, 0.96, alpha * 0.32];
        // Chromatic fringe offsets (+/- 1.5px)
        self.hud_rect_grad_h(x, y - 1.4, mid, 1.0, [warm[0], warm[1], warm[2], 0.0], warm);
        self.hud_rect_grad_h(x + mid, y - 1.4, mid, 1.0, warm, [warm[0], warm[1], warm[2], 0.0]);
        self.hud_rect_grad_h(x, y + 1.4, mid, 1.0, [cool[0], cool[1], cool[2], 0.0], cool);
        self.hud_rect_grad_h(x + mid, y + 1.4, mid, 1.0, cool, [cool[0], cool[1], cool[2], 0.0]);
        // Crisp center hairline fading cleanly at both ends
        self.hud_rect_grad_h(x, y, mid, 1.1, zero, core);
        self.hud_rect_grad_h(x + mid, y, mid, 1.1, core, zero);
    }

    /// Razor-thin vertical optical calibration line with subtle warm/cool chromatic dispersion fringe.
    pub fn hud_chromatic_line_v(&mut self, x: f32, y: f32, h: f32, alpha: f32) {
        let mid = h * 0.5;
        let zero = [1.0, 0.96, 0.90, 0.0];
        let core = [0.95, 0.93, 0.88, alpha];
        let warm = [0.98, 0.42, 0.24, alpha * 0.30];
        let cool = [0.20, 0.82, 0.96, alpha * 0.30];
        self.hud_rect_grad_v(x - 1.4, y, 1.0, mid, [warm[0], warm[1], warm[2], 0.0], warm);
        self.hud_rect_grad_v(x - 1.4, y + mid, 1.0, mid, warm, [warm[0], warm[1], warm[2], 0.0]);
        self.hud_rect_grad_v(x + 1.4, y, 1.0, mid, [cool[0], cool[1], cool[2], 0.0], cool);
        self.hud_rect_grad_v(x + 1.4, y + mid, 1.0, mid, cool, [cool[0], cool[1], cool[2], 0.0]);
        self.hud_rect_grad_v(x, y, 1.1, mid, zero, core);
        self.hud_rect_grad_v(x, y + mid, 1.1, mid, core, zero);
    }

    /// Sleek diegetic bracketed selection bar (`┃   Active Option   ┃`) with luminous translucent wash & micro-ticks.
    pub fn hud_bracket_bar(&mut self, x: f32, y: f32, w: f32, h: f32, accent: [f32; 4], pulse: f32) {
        let half = w * 0.5;
        let edge_a = [accent[0], accent[1], accent[2], 0.03];
        let mid_a = [accent[0], accent[1], accent[2], 0.16 + pulse * 0.04];
        // Soft center-peaked luminous optical wash
        self.hud_rect_grad_h(x, y, half, h, edge_a, mid_a);
        self.hud_rect_grad_h(x + half, y, half, h, mid_a, edge_a);
        // Ultra-thin top & bottom hairline rails
        self.hud_chromatic_line_h(x - 18.0, y, w + 36.0, 0.38);
        self.hud_chromatic_line_h(x - 18.0, y + h, w + 36.0, 0.38);

        // Bold luminous vertical end-brackets with outer optical ticks
        let bw = 5.0;
        let cap_col = [0.98, 0.97, 0.94, 0.96];
        // Left bracket glow + core + tiny top/bottom notches
        self.hud_rect(x - 2.0, y - 3.0, bw + 4.0, h + 6.0, [accent[0], accent[1], accent[2], 0.28]);
        self.hud_rect(x, y - 1.0, bw, h + 2.0, cap_col);
        self.hud_rect(x - 7.0, y - 1.0, 4.0, 4.0, cap_col);
        self.hud_rect(x - 7.0, y + h - 3.0, 4.0, 4.0, cap_col);

        // Right bracket glow + core + tiny top/bottom notches
        let rx = x + w - bw;
        self.hud_rect(rx - 2.0, y - 3.0, bw + 4.0, h + 6.0, [accent[0], accent[1], accent[2], 0.28]);
        self.hud_rect(rx, y - 1.0, bw, h + 2.0, cap_col);
        self.hud_rect(rx + bw + 3.0, y - 1.0, 4.0, 4.0, cap_col);
        self.hud_rect(rx + bw + 3.0, y + h - 3.0, 4.0, 4.0, cap_col);
    }

    /// Batches proportional high-res SDF typography directly into the single unified HUD vertex buffer
    /// (ZERO per-string draw calls and ZERO 768 KB VBO reallocations!).
    pub fn hud_text_ex(
        &mut self,
        x: f32,
        y: f32,
        px_h: f32,
        tracking: f32,
        weight: f32,
        glow: f32,
        color: [f32; 4],
        text: &str,
    ) {
        if text.is_empty() { return; }
        let cw = px_h * 0.75; // Exact 48:64 cell aspect ratio
        let ch = px_h;
        let inv_cols = 1.0 / FONT_COLS as f32;
        let inv_rows = 1.0 / FONT_ROWS as f32;
        let sdf = [weight.max(0.05), glow];
        let mut cx = x;
        for b in text.bytes() {
            let g = if (32..=127).contains(&b) { (b - 32) as u32 } else { 0 };
            if b != b' ' {
                if self.hud_verts.len() + 6 > MAX_HUD_VERTS {
                    break;
                }
                let col = g % FONT_COLS;
                let row = g / FONT_COLS;
                let u0 = col as f32 * inv_cols;
                let v0 = row as f32 * inv_rows;
                let u1 = u0 + inv_cols;
                let v1 = v0 + inv_rows;
                let x0 = cx - px_h * 0.10; // Align visual glyph left edge flush with `x`
                let x2 = x0 + cw;
                let y2 = y + ch;
                self.hud_verts.push(HudVert { pos: [x0, y], uv: [u0, v0], color, sdf });
                self.hud_verts.push(HudVert { pos: [x2, y], uv: [u1, v0], color, sdf });
                self.hud_verts.push(HudVert { pos: [x2, y2], uv: [u1, v1], color, sdf });
                self.hud_verts.push(HudVert { pos: [x0, y], uv: [u0, v0], color, sdf });
                self.hud_verts.push(HudVert { pos: [x2, y2], uv: [u1, v1], color, sdf });
                self.hud_verts.push(HudVert { pos: [x0, y2], uv: [u0, v1], color, sdf });
            }
            cx += (glyph_advance(b) + tracking) * px_h;
        }
    }

    pub fn hud_text_centered_ex(
        &mut self,
        cx: f32,
        y: f32,
        px_h: f32,
        tracking: f32,
        weight: f32,
        glow: f32,
        color: [f32; 4],
        text: &str,
    ) {
        let w = measure_text_px(text, px_h, tracking);
        self.hud_text_ex(cx - w * 0.5, y, px_h, tracking, weight, glow, color, text);
    }

    pub fn hud_text(&mut self, x: f32, y: f32, scale: f32, color: [f32; 4], text: &str) {
        self.hud_text_ex(x, y, scale * 12.0, 0.03, 0.48, 0.16, color, text);
    }

    pub fn hud_text_centered(&mut self, cx: f32, y: f32, scale: f32, color: [f32; 4], text: &str) {
        self.hud_text_centered_ex(cx, y, scale * 12.0, 0.03, 0.48, 0.16, color, text);
    }

    /// Flushes ALL accumulated HUD rects & SDF text in ONE single `glBufferSubData` + ONE `glDrawArrays`!
    pub fn flush_hud(&mut self) {
        let count = self.hud_verts.len().min(MAX_HUD_VERTS);
        if count == 0 {
            return;
        }
        self.last_hud_draws += 1;
        unsafe {
            glDisable(GL_DEPTH_TEST);
            glDisable(GL_CULL_FACE);
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            (self.gl.glUseProgram)(self.prog_hud);
            (self.gl.glUniform2f)(self.u_hud_screen, self.w as f32, self.h as f32);
            (self.gl.glActiveTexture)(GL_TEXTURE0);
            glBindTexture(GL_TEXTURE_2D, self.font_tex);
            (self.gl.glBindVertexArray)(self.hud_vao);
            (self.gl.glBindBuffer)(GL_ARRAY_BUFFER, self.hud_vbo);
            (self.gl.glBufferSubData)(
                GL_ARRAY_BUFFER,
                0,
                (count * std::mem::size_of::<HudVert>()) as isize,
                self.hud_verts.as_ptr() as *const c_void,
            );
            glDrawArrays(GL_TRIANGLES, 0, count as i32);
            glDisable(GL_BLEND);
            glEnable(GL_CULL_FACE);
            glEnable(GL_DEPTH_TEST);
        }
        self.hud_verts.clear();
    }

    pub fn end_frame(&mut self) {
        self.last_hud_draws = 0;
        self.flush_hud();
    }

    fn ensure_present_pbos(&mut self) {
        if self.present_pbos[0] != 0 && self.pbo_w == self.w && self.pbo_h == self.h {
            return;
        }
        let bytes = (self.w as usize) * (self.h as usize) * 4;
        if bytes == 0 {
            return;
        }
        unsafe {
            if self.present_pbos[0] == 0 {
                (self.gl.glGenBuffers)(2, self.present_pbos.as_mut_ptr());
            }
            for &pbo in &self.present_pbos {
                (self.gl.glBindBuffer)(GL_PIXEL_PACK_BUFFER, pbo);
                (self.gl.glBufferData)(GL_PIXEL_PACK_BUFFER, bytes as isize, std::ptr::null(), GL_STREAM_READ);
            }
            (self.gl.glBindBuffer)(GL_PIXEL_PACK_BUFFER, 0);
        }
        self.pbo_w = self.w;
        self.pbo_h = self.h;
        self.pbo_idx = 0;
        self.pbo_primed = false;
    }

    /// Presents the OpenGL backbuffer via double-buffered asynchronous PBOs (`GL_PIXEL_PACK_BUFFER`)
    /// to eliminate synchronous `glReadPixels` CPU-GPU pipeline stalls on Optimus laptops!
    pub fn present_backbuffer_gdi(&mut self, win: &crate::win32::Window) {
        if self.w == 0 || self.h == 0 {
            return;
        }
        self.ensure_present_pbos();
        let write_idx = self.pbo_idx;
        let read_idx = write_idx ^ 1;
        let w = self.w;
        let h = self.h;

        unsafe {
            glReadBuffer(GL_BACK_BUF);
            glPixelStorei(GL_PACK_ALIGNMENT, 4);

            // 1. Issue non-blocking async DMA readback into PBO[write_idx]
            (self.gl.glBindBuffer)(GL_PIXEL_PACK_BUFFER, self.present_pbos[write_idx]);
            glReadPixels(0, 0, w as i32, h as i32, GL_BGRA, GL_UNSIGNED_BYTE, std::ptr::null_mut());

            // 2. Map already-finished previous frame PBO (or current on frame 0) and blit zero-copy via GDI!
            let map_pbo = if self.pbo_primed {
                self.present_pbos[read_idx]
            } else {
                self.pbo_primed = true;
                self.present_pbos[write_idx]
            };
            (self.gl.glBindBuffer)(GL_PIXEL_PACK_BUFFER, map_pbo);
            let ptr = (self.gl.glMapBuffer)(GL_PIXEL_PACK_BUFFER, GL_READ_ONLY);
            if !ptr.is_null() {
                win.present_bgra_ptr(w, h, ptr as *const c_void);
                (self.gl.glUnmapBuffer)(GL_PIXEL_PACK_BUFFER);
                (self.gl.glBindBuffer)(GL_PIXEL_PACK_BUFFER, 0);
            } else {
                (self.gl.glBindBuffer)(GL_PIXEL_PACK_BUFFER, 0);
                let (pw, ph, bgra) = self.read_backbuffer_bgra();
                win.present_bgra_ptr(pw, ph, bgra.as_ptr() as *const c_void);
            }
        }
        self.pbo_idx = read_idx;
    }

    /// Runs a live GPU verification of the double-buffered async PBO readback + GDI present pipeline
    /// and returns the mapped PBO mean RGB brightness (proving zero black-screen & zero GL errors).
    pub fn verify_pbo_present(&mut self, win: &crate::win32::Window) -> Result<f32, String> {
        if self.w == 0 || self.h == 0 {
            return Err("Invalid viewport for PBO verification".into());
        }
        // Prime & cycle both ping-pong PBOs
        self.present_backbuffer_gdi(win);
        self.present_backbuffer_gdi(win);
        let read_pbo = self.present_pbos[self.pbo_idx ^ 1];
        let mut mean = 0.0f32;
        let err = unsafe {
            (self.gl.glBindBuffer)(GL_PIXEL_PACK_BUFFER, read_pbo);
            let ptr = (self.gl.glMapBuffer)(GL_PIXEL_PACK_BUFFER, GL_READ_ONLY) as *const u8;
            if !ptr.is_null() {
                let px_count = (self.w as usize) * (self.h as usize);
                let step = (px_count / 4096).max(1);
                let mut sum = 0u64;
                let mut n = 0u64;
                let mut i = 0usize;
                while i < px_count {
                    let b = *ptr.add(i * 4) as u64;
                    let g = *ptr.add(i * 4 + 1) as u64;
                    let r = *ptr.add(i * 4 + 2) as u64;
                    sum += r + g + b;
                    n += 3;
                    i += step;
                }
                mean = sum as f32 / n.max(1) as f32;
                (self.gl.glUnmapBuffer)(GL_PIXEL_PACK_BUFFER);
            }
            (self.gl.glBindBuffer)(GL_PIXEL_PACK_BUFFER, 0);
            glGetError()
        };
        if err != 0 {
            return Err(format!("Async PBO present produced OpenGL error 0x{err:X}"));
        }
        if mean < 8.0 {
            return Err(format!("Async PBO mapped buffer appears black/empty (mean={mean:.1})"));
        }
        Ok(mean)
    }

    pub fn read_backbuffer_bgra(&mut self) -> (u32, u32, &[u8]) {
        let need = (self.w as usize) * (self.h as usize) * 4;
        if self.present_buf.len() != need {
            self.present_buf.resize(need, 0);
        }
        unsafe {
            (self.gl.glBindBuffer)(GL_PIXEL_PACK_BUFFER, 0);
            glReadBuffer(GL_BACK_BUF);
            glPixelStorei(GL_PACK_ALIGNMENT, 4);
            glReadPixels(
                0, 0, self.w as i32, self.h as i32,
                GL_BGRA, GL_UNSIGNED_BYTE,
                self.present_buf.as_mut_ptr() as *mut c_void,
            );
        }
        (self.w, self.h, &self.present_buf)
    }

    pub fn capture_png<P: AsRef<Path>>(&self, path: P) -> Result<f32, String> {
        let mut buf = vec![0u8; (self.w * self.h * 3) as usize];
        let err = unsafe {
            (self.gl.glBindBuffer)(GL_PIXEL_PACK_BUFFER, 0);
            glFinish();
            glReadBuffer(GL_BACK_BUF);
            glPixelStorei(GL_PACK_ALIGNMENT, 1);
            glReadPixels(0, 0, self.w as i32, self.h as i32, GL_RGB, GL_UNSIGNED_BYTE, buf.as_mut_ptr() as *mut c_void);
            glGetError()
        };
        if err != 0 {
            eprintln!("[GL WARN] glGetError=0x{err:X} at capture {}", path.as_ref().display());
        }
        let sum: u64 = buf.iter().map(|&b| b as u64).sum();
        let mean = sum as f32 / buf.len().max(1) as f32;
        png::save_rgb_png_flipped(path, self.w, self.h, &buf).map_err(|e| e.to_string())?;
        Ok(mean)
    }
}

// =========================================================================
// GLSL 140 / 330 SHADERS — HDR LINEAR PIPELINE + BUMP + BLOOM + OPTICAL HUD
// =========================================================================

const FULLSCREEN_VERT: &str = r#"#version 140
out vec2 v_uv;
void main() {
    vec2 p = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);
    v_uv = p * 0.5 + 0.5;
    gl_Position = vec4(p, 0.9999, 1.0);
}
"#;

const SKY_FRAG: &str = r#"#version 140
in vec2 v_uv;
uniform vec3 u_cam_fwd;
uniform vec3 u_sun_dir;
uniform float u_bullet_time;
uniform float u_time;
out vec4 o_color;
void main() {
    vec2 ndc = v_uv * 2.0 - 1.0;
    float pitch = clamp(u_cam_fwd.y + ndc.y * 0.55, -1.0, 1.0);
    // Atmospheric subterranean industrial dusk-alabaster sky (linear HDR)
    vec3 abyss   = vec3(0.018, 0.024, 0.036);
    vec3 horizon = vec3(0.18, 0.21, 0.25);
    vec3 zenith  = vec3(0.36, 0.40, 0.44);
    vec3 col = (pitch >= 0.0)
        ? mix(horizon, zenith, pow(max(pitch, 1e-5), 0.55))
        : mix(horizon, abyss, pow(max(-pitch, 1e-5), 0.72));

    vec3 approx_dir = normalize(u_cam_fwd + vec3(ndc.x * 0.48, ndc.y * 0.48, 0.0));
    float sdot = max(dot(approx_dir, normalize(u_sun_dir)), 0.0);
    float sun_halo = pow(max(sdot, 1e-5), 7.0) * 0.65;
    float sun_core = pow(max(sdot, 1e-5), 64.0) * 2.2;
    col += vec3(1.15, 0.96, 0.72) * (sun_halo + sun_core);
    // Subtle moving industrial haze strata
    float haze = 0.04 * sin(ndc.y * 14.0 + u_time * 0.25) * (1.0 - abs(pitch));
    col += vec3(0.08, 0.09, 0.11) * max(haze, 0.0);
    col = mix(col, mix(col, vec3(0.08, 0.26, 0.36), 0.55), u_bullet_time);
    o_color = vec4(max(col, vec3(0.0)), 1.0);
}
"#;

const SHADOW_VERT: &str = r#"#version 140
in vec3 a_pos;
in mat4 a_model;
layout(std140) uniform FrameUniforms {
    mat4 u_view_proj;
    mat4 u_light_vp;
    vec4 u_cam_pos;
    vec4 u_sun_dir_time;
    vec4 u_fog_params;
    vec4 u_fx_params;
};
void main() {
    gl_Position = u_light_vp * (a_model * vec4(a_pos, 1.0));
}
"#;

const SHADOW_FRAG: &str = r#"#version 140
out vec4 o_color;
void main() { o_color = vec4(1.0); }
"#;

const SLAB_VERT: &str = r#"#version 140
in vec3 a_pos;
in vec3 a_normal;
in float a_ao;
in mat4 a_model;
in vec4 a_slab_state;
in vec4 a_albedo_tint;
in vec4 a_tri_offset;

layout(std140) uniform FrameUniforms {
    mat4 u_view_proj;
    mat4 u_light_vp;
    vec4 u_cam_pos;
    vec4 u_sun_dir_time;
    vec4 u_fog_params;
    vec4 u_fx_params;
};

out vec3 v_world_pos;
out vec3 v_world_nrm;
out vec3 v_tri_pos;
out vec3 v_tri_nrm;
out vec4 v_shadow_pos;
out vec4 v_slab_state;
out vec4 v_albedo_tint;
out float v_ao;

void main() {
    vec4 wp = a_model * vec4(a_pos, 1.0);
    v_world_pos = wp.xyz;
    vec3 scale = max(vec3(length(a_model[0].xyz), length(a_model[1].xyz), length(a_model[2].xyz)), vec3(1e-4));
    mat3 rot = mat3(a_model[0].xyz / scale.x, a_model[1].xyz / scale.y, a_model[2].xyz / scale.z);
    v_world_nrm = normalize(rot * (a_normal / scale));
    v_tri_pos = (a_pos * scale + a_tri_offset.xyz) * a_slab_state.w;
    v_tri_nrm = a_normal;
    v_shadow_pos = u_light_vp * vec4(wp.xyz + v_world_nrm * u_fx_params.z, 1.0);
    v_slab_state = a_slab_state;
    v_albedo_tint = a_albedo_tint;
    v_ao = a_ao;
    gl_Position = u_view_proj * wp;
}
"#;

const SLAB_FRAG: &str = r#"#version 140
#define MAX_POINT_LIGHTS 8

in vec3 v_world_pos;
in vec3 v_world_nrm;
in vec3 v_tri_pos;
in vec3 v_tri_nrm;
in vec4 v_shadow_pos;
in vec4 v_slab_state;
in vec4 v_albedo_tint;
in float v_ao;

layout(std140) uniform FrameUniforms {
    mat4 u_view_proj;
    mat4 u_light_vp;
    vec4 u_cam_pos;
    vec4 u_sun_dir_time;
    vec4 u_fog_params;
    vec4 u_fx_params;
};

layout(std140) uniform LightUniforms {
    vec4 u_light_pos_rad[MAX_POINT_LIGHTS];
    vec4 u_light_col_int[MAX_POINT_LIGHTS];
    ivec4 u_light_count;
};

uniform sampler2D u_concrete_pack;
uniform sampler2DShadow u_shadow_map;
uniform vec2 u_shadow_texel;
uniform vec4 u_quality; // x=shadow_mode(0=off,1=1tap,2=4tap,3=9tap), y=triplanar(0=uv,1=uv+bump,2=tri+bump), z=max_lights

out vec4 o_color;

const vec3 COL_VERMILION   = vec3(0.92, 0.06, 0.025);
const vec3 COL_BRASS       = vec3(1.15, 0.48, 0.04);
const vec3 COL_CYAN        = vec3(0.04, 0.62, 0.88);
const vec3 COL_SUN_ALAB    = vec3(1.42, 1.24, 0.98);
const vec3 COL_SKY_HEMI    = vec3(0.18, 0.23, 0.29);
const vec3 COL_GROUND_HEMI = vec3(0.035, 0.038, 0.044);

float sample_shadow(vec4 sp, float mode) {
    if (mode < 0.5) {
        return 1.0;
    }
    vec3 proj = sp.xyz / sp.w * 0.5 + 0.5;
    if (proj.z >= 1.0 || proj.x <= 0.0 || proj.x >= 1.0 || proj.y <= 0.0 || proj.y >= 1.0) {
        return 1.0;
    }
    if (mode < 1.5) {
        return texture(u_shadow_map, vec3(proj.xy, proj.z));
    }
    vec2 o = u_shadow_texel * 1.1;
    if (mode < 2.5) {
        // Medium preset: 4-tap PCF box filter
        float s = 0.0;
        s += texture(u_shadow_map, vec3(proj.xy + vec2(-o.x, -o.y), proj.z));
        s += texture(u_shadow_map, vec3(proj.xy + vec2( o.x, -o.y), proj.z));
        s += texture(u_shadow_map, vec3(proj.xy + vec2(-o.x,  o.y), proj.z));
        s += texture(u_shadow_map, vec3(proj.xy + vec2( o.x,  o.y), proj.z));
        return s * 0.25;
    }
    // High preset: 9-tap PCF filter
    float s = 0.0;
    s += texture(u_shadow_map, vec3(proj.xy + vec2(-o.x, -o.y), proj.z));
    s += texture(u_shadow_map, vec3(proj.xy + vec2( 0.0, -o.y), proj.z));
    s += texture(u_shadow_map, vec3(proj.xy + vec2( o.x, -o.y), proj.z));
    s += texture(u_shadow_map, vec3(proj.xy + vec2(-o.x,  0.0), proj.z));
    s += texture(u_shadow_map, vec3(proj.xy,                    proj.z));
    s += texture(u_shadow_map, vec3(proj.xy + vec2( o.x,  0.0), proj.z));
    s += texture(u_shadow_map, vec3(proj.xy + vec2(-o.x,  o.y), proj.z));
    s += texture(u_shadow_map, vec3(proj.xy + vec2( 0.0,  o.y), proj.z));
    s += texture(u_shadow_map, vec3(proj.xy + vec2( o.x,  o.y), proj.z));
    return s * (1.0 / 9.0);
}

void main() {
    vec3 N0 = normalize(v_world_nrm);
    vec3 V = normalize(u_cam_pos.xyz - v_world_pos);
    vec3 L = normalize(u_sun_dir_time.xyz);

    // Preset-aware concrete texturing: High = 3-tap triplanar; Low/Medium = fast 1-tap dominant-axis UV!
    vec4 tex;
    if (u_quality.y > 1.5) {
        vec3 tw = abs(normalize(v_tri_nrm));
        tw = tw * tw; tw = tw * tw;
        tw /= max(tw.x + tw.y + tw.z, 1e-5);
        tex = texture(u_concrete_pack, v_tri_pos.yz) * tw.x
            + texture(u_concrete_pack, v_tri_pos.xz) * tw.y
            + texture(u_concrete_pack, v_tri_pos.xy) * tw.z;
    } else {
        vec3 an = abs(v_tri_nrm);
        vec2 uv = (an.y >= an.x && an.y >= an.z) ? v_tri_pos.xz
                : (an.x >= an.z ? v_tri_pos.yz : v_tri_pos.xy);
        tex = texture(u_concrete_pack, uv);
    }

    // Architectural bump relief (disabled on Low preset for max fragment throughput!)
    vec3 N = N0;
    if (u_quality.y > 0.5) {
        float h_bump = tex.r * 0.35 + tex.g * 0.65;
        vec3 dpdx = dFdx(v_world_pos);
        vec3 dpdy = dFdy(v_world_pos);
        float dhdx = dFdx(h_bump);
        float dhdy = dFdy(h_bump);
        vec3 r1 = cross(dpdy, N0);
        vec3 r2 = cross(N0, dpdx);
        float det = dot(dpdx, r1);
        if (abs(det) >= 1e-6) {
            vec3 surf_grad = sign(det) * (dhdx * r1 + dhdy * r2);
            N = normalize(abs(det) * N0 - surf_grad * 0.095);
        }
    }

    // Albedo + weathered grime gradient near floor/shaft + Soviet vermilion hazard stripes
    float grime = mix(0.74, 1.04, clamp((v_world_pos.y + 0.5) * 0.16, 0.0, 1.0));
    vec3 albedo = v_albedo_tint.rgb * mix(0.68, 1.18, tex.r) * grime;
    float band = v_slab_state.z * step(0.80, fract(v_world_pos.y * 0.34)) * (1.0 - abs(v_world_nrm.y));
    albedo = mix(albedo, COL_VERMILION * 0.92, band * 0.92);

    float rough = clamp(tex.a + v_albedo_tint.a, 0.22, 0.96);
    float spec_exp = mix(56.0, 8.0, rough);
    float ao = mix(0.26, 1.0, v_ao * tex.g);

    // Directional key skylight + preset-scaled shadows + Schlick grazing Fresnel
    float ndotl = max(dot(N, L), 0.0);
    float shadow = (ndotl > 0.0) ? sample_shadow(v_shadow_pos, u_quality.x) : 0.0;
    vec3 H_sun = normalize(L + V);
    float fresnel = pow(max(1.0 - max(dot(N, V), 0.0), 0.0), 4.0);
    float spec_sun = pow(max(dot(N, H_sun), 1e-5), spec_exp) * (1.0 - rough) * (0.42 + 0.35 * fresnel);

    vec3 hemi = mix(COL_GROUND_HEMI, COL_SKY_HEMI, N.y * 0.5 + 0.5);
    vec3 lit = hemi * albedo * ao
             + (albedo * ndotl + vec3(spec_sun)) * COL_SUN_ALAB * (0.04 + 0.96 * shadow)
             + COL_SKY_HEMI * (fresnel * 0.14 * ao);

    // Dynamic point lights capped by preset (Low/Med: 4, High: 8)
    int n_lights = min(u_light_count.x, min(int(u_quality.z + 0.5), MAX_POINT_LIGHTS));
    for (int i = 0; i < n_lights; ++i) {
        vec3 to_l = u_light_pos_rad[i].xyz - v_world_pos;
        float d2 = dot(to_l, to_l);
        float att = clamp(1.0 - d2 * u_light_pos_rad[i].w, 0.0, 1.0);
        att *= att;
        if (att > 0.001) {
            vec3 ld = to_l * inversesqrt(max(d2, 1e-5));
            float nl = max(dot(N, ld), 0.0);
            vec3 lh = normalize(ld + V);
            float sp = pow(max(dot(N, lh), 1e-5), spec_exp) * (1.0 - rough) * 0.52;
            lit += (albedo * nl + vec3(sp)) * u_light_col_int[i].rgb * (u_light_col_int[i].w * att);
        }
    }

    // Incandescent Voronoi fracture magma (HDR > 2.5 triggers bloom!)
    float frac = v_slab_state.x;
    float stress = v_slab_state.y;
    if (frac > 0.005 || stress > 0.005) {
        float pulse = 0.78 + 0.22 * sin(u_sun_dir_time.w * 11.0 + v_world_pos.y * 2.0);
        float width = mix(0.038, 0.32, frac) + stress * 0.055;
        float crack = 1.0 - smoothstep(width * 0.26, width, tex.b);
        float hot_core = 1.0 - smoothstep(0.0, width * 0.36, tex.b);
        vec3 crack_col = mix(COL_VERMILION, COL_BRASS * 1.4, hot_core * frac);
        float gain = (frac * 4.8 + stress * 1.15) * pulse;
        lit = mix(lit, lit * 0.16, crack * frac);
        lit += crack_col * (crack * gain);
    }

    // Atmospheric distance haze & abyssal elevator shaft fog (linear HDR)
    float dist = length(u_cam_pos.xyz - v_world_pos);
    float fog_dist = 1.0 - exp(-(dist * u_fog_params.a) * (dist * u_fog_params.a));
    float pit_depth = max(u_fx_params.y - v_world_pos.y, 0.0);
    float fog_pit = 1.0 - exp(-pit_depth * 0.11);
    float fog = clamp(max(fog_dist, fog_pit), 0.0, 0.94);
    vec3 fog_col = mix(u_fog_params.rgb, vec3(0.03, 0.04, 0.06), clamp(pit_depth * 0.14, 0.0, 1.0));
    lit = mix(lit, fog_col, fog);

    // Output LINEAR HDR (bloom + ACES tone map happen in post-process!)
    o_color = vec4(max(lit, vec3(0.0)), 1.0);
}
"#;

const ENTITY_VERT: &str = r#"#version 140
in vec3 a_pos;
in vec3 a_normal;
in float a_ao;
layout(std140) uniform FrameUniforms {
    mat4 u_view_proj;
    mat4 u_light_vp;
    vec4 u_cam_pos;
    vec4 u_sun_dir_time;
    vec4 u_fog_params;
    vec4 u_fx_params;
};
uniform mat4 u_model;
out vec3 v_world_pos;
out vec3 v_world_nrm;
out vec3 v_local_pos;
out float v_ao;
void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    v_world_pos = wp.xyz;
    v_local_pos = a_pos;
    vec3 scale = max(vec3(length(u_model[0].xyz), length(u_model[1].xyz), length(u_model[2].xyz)), vec3(1e-4));
    mat3 rot = mat3(u_model[0].xyz / scale.x, u_model[1].xyz / scale.y, u_model[2].xyz / scale.z);
    v_world_nrm = normalize(rot * (a_normal / scale));
    v_ao = a_ao;
    gl_Position = u_view_proj * wp;
}
"#;

const ENTITY_FRAG: &str = r#"#version 140
#define MAX_POINT_LIGHTS 8
in vec3 v_world_pos;
in vec3 v_world_nrm;
in vec3 v_local_pos;
in float v_ao;
layout(std140) uniform FrameUniforms {
    mat4 u_view_proj;
    mat4 u_light_vp;
    vec4 u_cam_pos;
    vec4 u_sun_dir_time;
    vec4 u_fog_params;
    vec4 u_fx_params;
};
layout(std140) uniform LightUniforms {
    vec4 u_light_pos_rad[MAX_POINT_LIGHTS];
    vec4 u_light_col_int[MAX_POINT_LIGHTS];
    ivec4 u_light_count;
};
uniform vec3 u_color;
uniform vec3 u_emissive;
uniform float u_metallic;
out vec4 o_color;

void main() {
    vec3 N = normalize(v_world_nrm);
    vec3 V = normalize(u_cam_pos.xyz - v_world_pos);
    vec3 L = normalize(u_sun_dir_time.xyz);
    // Subtle machined steel micro-grain for metallic surfaces
    float brush = 0.94 + 0.06 * sin(v_local_pos.z * 110.0 + v_local_pos.x * 35.0);
    vec3 base = u_color * mix(1.0, brush, u_metallic);

    float ndl = max(dot(N, L), 0.0);
    vec3 H = normalize(L + V);
    float spec = pow(max(dot(N, H), 1e-5), mix(20.0, 84.0, u_metallic)) * (0.28 + 0.95 * u_metallic);
    float rim = pow(max(1.0 - max(dot(N, V), 0.0), 1e-5), 3.2) * (0.26 + 0.42 * u_metallic);
    vec3 hemi = mix(vec3(0.055, 0.06, 0.07), vec3(0.26, 0.31, 0.38), N.y * 0.5 + 0.5);
    vec3 spec_tint = mix(vec3(1.0, 0.96, 0.88), base * 1.45 + vec3(0.25), u_metallic * 0.65);

    vec3 lit = (hemi * v_ao + vec3(1.32, 1.18, 0.96) * ndl) * base
             + spec_tint * spec
             + vec3(0.45, 0.56, 0.68) * rim;

    int nl = min(u_light_count.x, MAX_POINT_LIGHTS);
    for (int i = 0; i < nl; ++i) {
        vec3 tl = u_light_pos_rad[i].xyz - v_world_pos;
        float d2 = dot(tl, tl);
        float att = clamp(1.0 - d2 * u_light_pos_rad[i].w, 0.0, 1.0);
        att *= att;
        if (att > 0.001) {
            vec3 ld = tl * inversesqrt(max(d2, 1e-5));
            float nl2 = max(dot(N, ld), 0.0);
            vec3 lh = normalize(ld + V);
            float sp2 = pow(max(dot(N, lh), 1e-5), mix(18.0, 64.0, u_metallic)) * (0.2 + 0.7 * u_metallic);
            lit += (base * nl2 + spec_tint * sp2) * u_light_col_int[i].rgb * (u_light_col_int[i].w * att);
        }
    }
    lit += u_emissive * 1.35;

    float dist = length(u_cam_pos.xyz - v_world_pos);
    float fog = clamp(1.0 - exp(-(dist * u_fog_params.a * 0.72) * (dist * u_fog_params.a * 0.72)), 0.0, 0.78);
    lit = mix(lit, u_fog_params.rgb, fog);

    o_color = vec4(max(lit, vec3(0.0)), 1.0);
}
"#;

const RICH_ENTITY_VERT: &str = r#"#version 140
in vec3 a_pos;
in vec3 a_normal;
in float a_ao;
in vec3 a_color;
in vec3 a_emissive;
in float a_metallic;

layout(std140) uniform FrameUniforms {
    mat4 u_view_proj;
    mat4 u_light_vp;
    vec4 u_cam_pos;
    vec4 u_sun_dir_time;
    vec4 u_fog_params;
    vec4 u_fx_params;
};
uniform mat4 u_model;

out vec3 v_world_pos;
out vec3 v_world_nrm;
out vec3 v_local_pos;
out float v_ao;
out vec3 v_color;
out vec3 v_emissive;
out float v_metallic;

void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    v_world_pos = wp.xyz;
    v_local_pos = a_pos;
    vec3 scale = max(vec3(length(u_model[0].xyz), length(u_model[1].xyz), length(u_model[2].xyz)), vec3(1e-4));
    mat3 rot = mat3(u_model[0].xyz / scale.x, u_model[1].xyz / scale.y, u_model[2].xyz / scale.z);
    v_world_nrm = normalize(rot * (a_normal / scale));
    v_ao = a_ao;
    v_color = a_color;
    v_emissive = a_emissive;
    v_metallic = a_metallic;
    gl_Position = u_view_proj * wp;
}
"#;

const RICH_ENTITY_FRAG: &str = r#"#version 140
#define MAX_POINT_LIGHTS 8

in vec3 v_world_pos;
in vec3 v_world_nrm;
in vec3 v_local_pos;
in float v_ao;
in vec3 v_color;
in vec3 v_emissive;
in float v_metallic;

layout(std140) uniform FrameUniforms {
    mat4 u_view_proj;
    mat4 u_light_vp;
    vec4 u_cam_pos;
    vec4 u_sun_dir_time;
    vec4 u_fog_params;
    vec4 u_fx_params;
};
layout(std140) uniform LightUniforms {
    vec4 u_light_pos_rad[MAX_POINT_LIGHTS];
    vec4 u_light_col_int[MAX_POINT_LIGHTS];
    ivec4 u_light_count;
};

uniform vec3 u_tint;
uniform vec3 u_flash;
uniform float u_emissive_boost;

out vec4 o_color;

void main() {
    vec3 N = normalize(v_world_nrm);
    vec3 V = normalize(u_cam_pos.xyz - v_world_pos);
    vec3 L = normalize(u_sun_dir_time.xyz);

    // Subtle machined metal grain ONLY on metallic plates (keeps organic skin matte and natural)
    float brush = 0.94 + 0.06 * sin(v_local_pos.z * 95.0 + v_local_pos.y * 55.0 + v_local_pos.x * 40.0);
    vec3 base = v_color * u_tint * mix(1.0, brush, smoothstep(0.25, 0.85, v_metallic));

    // Directional skylight key + subtle cool studio fill (high-contrast sculpted look!)
    float ndl = max(dot(N, L), 0.0);
    vec3 L_fill = normalize(vec3(-L.x, 0.35, -L.z));
    float ndf = max(dot(N, L_fill), 0.0);
    vec3 H = normalize(L + V);
    float spec_pow = mix(14.0, 92.0, v_metallic);
    float spec = pow(max(dot(N, H), 1e-5), spec_pow) * (0.14 + 0.88 * v_metallic);
    float rim = pow(max(1.0 - max(dot(N, V), 0.0), 1e-5), 3.0) * (0.16 + 0.34 * v_metallic);
    vec3 hemi = mix(vec3(0.055, 0.065, 0.082), vec3(0.24, 0.28, 0.34), N.y * 0.5 + 0.5);
    vec3 spec_tint = mix(vec3(1.0, 0.96, 0.90), base * 1.85 + vec3(0.14), v_metallic * 0.78);

    vec3 lit = (hemi * v_ao + vec3(1.28, 1.15, 0.95) * ndl + vec3(0.24, 0.31, 0.40) * ndf * 0.52) * base
             + spec_tint * spec
             + mix(vec3(0.34, 0.46, 0.58), base * 1.3 + vec3(0.16), v_metallic * 0.55) * rim;

    int nl = min(u_light_count.x, MAX_POINT_LIGHTS);
    for (int i = 0; i < nl; ++i) {
        vec3 tl = u_light_pos_rad[i].xyz - v_world_pos;
        float d2 = dot(tl, tl);
        float att = clamp(1.0 - d2 * u_light_pos_rad[i].w, 0.0, 1.0);
        att *= att;
        if (att > 0.001) {
            vec3 ld = tl * inversesqrt(max(d2, 1e-5));
            float nl2 = max(dot(N, ld), 0.0);
            vec3 lh = normalize(ld + V);
            float sp2 = pow(max(dot(N, lh), 1e-5), mix(16.0, 68.0, v_metallic)) * (0.18 + 0.75 * v_metallic);
            lit += (base * nl2 + spec_tint * sp2) * u_light_col_int[i].rgb * (u_light_col_int[i].w * att);
        }
    }

    // Per-vertex HDR emissives (diamond reactor core, quad-cannon bores, ruby crystals, sigil)
    lit += v_emissive * u_emissive_boost + u_flash;

    float dist = length(u_cam_pos.xyz - v_world_pos);
    float fog = clamp(1.0 - exp(-(dist * u_fog_params.a * 0.65) * (dist * u_fog_params.a * 0.65)), 0.0, 0.72);
    lit = mix(lit, u_fog_params.rgb, fog);

    o_color = vec4(max(lit, vec3(0.0)), 1.0);
}
"#;

const VFX_VERT: &str = r#"#version 140
in vec3 a_pos;
in mat4 a_model;
in vec4 a_color;
layout(std140) uniform FrameUniforms {
    mat4 u_view_proj;
    mat4 u_light_vp;
    vec4 u_cam_pos;
    vec4 u_sun_dir_time;
    vec4 u_fog_params;
    vec4 u_fx_params;
};
out vec4 v_color;
void main() {
    v_color = a_color;
    gl_Position = u_view_proj * (a_model * vec4(a_pos, 1.0));
}
"#;

const VFX_FRAG: &str = r#"#version 140
in vec4 v_color;
out vec4 o_color;
void main() {
    // Boost vivid emissives slightly into HDR so bloom catches tracers, parry bolts & sparks!
    o_color = vec4(v_color.rgb * 1.45, v_color.a);
}
"#;

const BLOOM_EXTRACT_FRAG: &str = r#"#version 140
in vec2 v_uv;
uniform sampler2D u_scene;
out vec4 o_color;
void main() {
    vec3 c = texture(u_scene, v_uv).rgb;
    float luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
    float threshold = 0.78;
    float knee = 0.45;
    float soft = clamp(luma - threshold + knee, 0.0, 2.0 * knee);
    soft = (soft * soft) / (4.0 * knee + 1e-4);
    float contrib = max(luma - threshold, soft) / max(luma, 1e-4);
    o_color = vec4(c * clamp(contrib, 0.0, 2.5), 1.0);
}
"#;

const BLOOM_BLUR_FRAG: &str = r#"#version 140
in vec2 v_uv;
uniform sampler2D u_src;
uniform vec2 u_dir;
out vec4 o_color;
void main() {
    vec3 sum = texture(u_src, v_uv).rgb * 0.227027;
    sum += (texture(u_src, v_uv + u_dir * 1.0).rgb + texture(u_src, v_uv - u_dir * 1.0).rgb) * 0.1945946;
    sum += (texture(u_src, v_uv + u_dir * 2.0).rgb + texture(u_src, v_uv - u_dir * 2.0).rgb) * 0.1216216;
    sum += (texture(u_src, v_uv + u_dir * 3.0).rgb + texture(u_src, v_uv - u_dir * 3.0).rgb) * 0.054054;
    sum += (texture(u_src, v_uv + u_dir * 4.0).rgb + texture(u_src, v_uv - u_dir * 4.0).rgb) * 0.016216;
    o_color = vec4(sum, 1.0);
}
"#;

const POST_FRAG: &str = r#"#version 140
in vec2 v_uv;
uniform sampler2D u_scene;
uniform sampler2D u_bloom;
uniform vec4 u_params0; // x=exposure, y=bloom, z=ca, w=vignette
uniform vec4 u_params1; // x=grain, y=scanlines, z=time, w=menu_optics
uniform vec4 u_params2; // x=bullet_time, y=hurt_flash, z=aspect, w=0
out vec4 o_color;

vec3 aces_filmic(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

void main() {
    vec2 centered = v_uv - 0.5;
    float r2 = dot(centered, centered);

    // 1. Radial Optical Chromatic Aberration (skipped cleanly when disabled / Low preset!)
    vec3 col;
    if (u_params0.z > 0.001) {
        float ca = u_params0.z * (0.0022 + r2 * 0.011 + u_params2.y * 0.006 + u_params2.x * 0.003);
        vec2 ca_dir = centered * ca;
        col.r = texture(u_scene, v_uv + ca_dir).r;
        col.g = texture(u_scene, v_uv).g;
        col.b = texture(u_scene, v_uv - ca_dir).b;
    } else {
        col = texture(u_scene, v_uv).rgb;
    }

    // 2. HDR Bloom composite (skipped cleanly when disabled / Low preset!)
    if (u_params0.y > 0.001) {
        vec3 bloom = texture(u_bloom, v_uv).rgb;
        if (u_params1.w > 0.05) {
            vec2 bo = centered * (0.007 * u_params1.w);
            bloom.r = mix(bloom.r, texture(u_bloom, v_uv + bo).r, 0.55);
            bloom.b = mix(bloom.b, texture(u_bloom, v_uv - bo).b, 0.55);
        }
        col += bloom * u_params0.y;
    }

    // 3. Moody optical menu framing + prismatic circular lens halo around overhead bunker spotlight
    if (u_params1.w > 0.05) {
        // Soft radial dark industrial depth behind center menu so typography reads with zero harsh boxes
        float center_veil = exp(-r2 * 4.2) * 0.42 * u_params1.w;
        col *= (1.0 - center_veil);
        vec2 lamp_d = (v_uv - vec2(0.5, 0.96)) * vec2(u_params2.z, 1.0);
        float ld = length(lamp_d);
        float ring_r = exp(-pow((ld - 0.24) * 16.0, 2.0));
        float ring_g = exp(-pow((ld - 0.230) * 16.0, 2.0));
        float ring_b = exp(-pow((ld - 0.220) * 16.0, 2.0));
        float core_glow = exp(-ld * ld * 14.0) * 0.45;
        col += (vec3(ring_r * 0.34, ring_g * 0.30, ring_b * 0.38) + vec3(1.0, 0.90, 0.72) * core_glow) * u_params1.w;
    }

    // 4. Bullet-time blueprint cyan shift & damage crimson edge pulse
    float bt = u_params2.x;
    if (bt > 0.001) {
        float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
        vec3 cool = mix(vec3(luma), col, 0.54) + vec3(0.03, 0.34, 0.48) * (0.14 * bt);
        col = mix(col, cool, bt * 0.72);
    }
    if (u_params2.y > 0.01) {
        col += vec3(0.55, 0.04, 0.02) * (u_params2.y * smoothstep(0.08, 0.52, r2));
    }

    // 5. ACES Filmic Tone Mapping + Moody Industrial Color Grading
    vec3 mapped = aces_filmic(col * u_params0.x);
    // Subtle warm highlights / cool-slate shadows split tone
    float lum = dot(mapped, vec3(0.2126, 0.7152, 0.0722));
    vec3 shadow_tint = vec3(0.95, 0.98, 1.04);
    vec3 hi_tint     = vec3(1.04, 1.00, 0.94);
    mapped *= mix(shadow_tint, hi_tint, smoothstep(0.15, 0.75, lum));
    // Gentle cinematic contrast polish
    mapped = clamp(mix(mapped, mapped * mapped * (3.0 - 2.0 * mapped), 0.14), 0.0, 1.0);

    // 6. Atmospheric Vignette
    float vig_amt = u_params0.w;
    float vig = 1.0 - smoothstep(0.18, 0.88, r2 * (1.2 + vig_amt * 1.65)) * clamp(vig_amt * 1.15, 0.0, 0.86);
    mapped *= vig;

    // 7. Ultra-subtle analog scanlines & fine film grain (kills dark banding!)
    if (u_params1.y > 0.001) {
        float sl = 0.5 + 0.5 * sin(gl_FragCoord.y * 3.14159);
        mapped *= 1.0 - u_params1.y * 0.14 * sl;
    }
    if (u_params1.x > 0.001) {
        float g = (hash12(gl_FragCoord.xy + fract(u_params1.z * 37.13) * 251.0) - 0.5) * u_params1.x;
        mapped = clamp(mapped + vec3(g), 0.0, 1.0);
    }

    o_color = vec4(pow(max(mapped, vec3(1e-5)), vec3(1.0 / 2.2)), 1.0);
}
"#;

const HUD_VERT: &str = r#"#version 140
in vec2 a_pos;
in vec2 a_uv;
in vec4 a_color;
in vec2 a_sdf;
uniform vec2 u_screen;
out vec2 v_uv;
out vec4 v_color;
out vec2 v_sdf;
void main() {
    vec2 ndc = (a_pos / u_screen) * 2.0 - 1.0;
    gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
    v_uv = a_uv;
    v_color = a_color;
    v_sdf = a_sdf;
}
"#;

const HUD_FRAG: &str = r#"#version 140
in vec2 v_uv;
in vec4 v_color;
in vec2 v_sdf;
uniform sampler2D u_font;
out vec4 o_color;

void main() {
    if (v_sdf.x > 0.01) {
        // High-resolution Signed-Distance-Field typography batched in the same draw call as rects!
        float weight = v_sdf.x;
        float glow = v_sdf.y;
        float sdf = texture(u_font, v_uv).a;
        float aa = clamp(fwidth(sdf) * 0.90, 0.012, 0.085);
        float core = smoothstep(weight - aa, weight + aa, sdf);
        float halo = smoothstep(0.16, weight, sdf) * glow;
        float shadow = smoothstep(0.24, weight - 0.03, sdf) * (1.0 - core) * 0.52;

        vec3 rgb = mix(vec3(0.02, 0.03, 0.04), v_color.rgb, clamp(core + halo * 1.2, 0.0, 1.0));
        float alpha = clamp(max(core, max(halo * 0.65, shadow)), 0.0, 1.0) * v_color.a;
        o_color = vec4(rgb, alpha);
    } else {
        o_color = v_color;
    }
}
"#;
