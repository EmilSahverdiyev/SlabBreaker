use std::ffi::CStr;
use std::os::raw::c_void;
use std::path::Path;

use slab_assets::{
    gen_chamfered_slab_mesh, gen_concrete_pack_tex, gen_core_relay_mesh, gen_drone_mesh,
    gen_revolver_meshes, gen_rubble_chunk_mesh, gen_stalker_mesh, gen_stencil_font_atlas,
    gen_unit_cube_mesh, MeshData, Vertex, FONT_COLS, FONT_GLYPH_H, FONT_GLYPH_W, FONT_ROWS,
};
use slab_math::{Mat4, Quat, Vec3};

use crate::gl33::*;
use crate::png;
use crate::shader::{bind_ubo, compile_program, uloc};

const SHADOW_RES: i32 = 1024;
const MAX_POINT_LIGHTS: usize = 8;
const MAX_SLAB_INSTANCES: usize = 512;
const MAX_HUD_VERTS: usize = 16_384;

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
struct HudVert {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
}

struct GpuMesh {
    vao: u32,
    index_count: i32,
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
        GpuMesh { vao, index_count: data.indices.len() as i32 }
    }
}

pub struct Renderer {
    gl: Gl33,
    w: u32,
    h: u32,

    prog_sky: u32,
    prog_shadow: u32,
    prog_slab: u32,
    prog_entity: u32,
    prog_vfx: u32,
    prog_hud: u32,

    ubo_frame: u32,
    ubo_light: u32,

    shadow_fbo: u32,
    shadow_tex: u32,
    concrete_tex: u32,
    font_tex: u32,

    slab_mesh: GpuMesh,
    slab_inst_vbo: u32,
    cube_mesh: GpuMesh,
    revolver_frame: GpuMesh,
    revolver_cyl: GpuMesh,
    relay_mesh: GpuMesh,
    drone_mesh: GpuMesh,
    stalker_mesh: GpuMesh,
    rubble_mesh: GpuMesh,
    sky_vao: u32,

    hud_vao: u32,
    hud_vbo: u32,
    hud_verts: Vec<HudVert>,
    present_buf: Vec<u8>,

    // Cached uniform locations
    u_ent_model: i32,
    u_ent_color: i32,
    u_ent_emissive: i32,
    u_ent_metallic: i32,
    u_vfx_model: i32,
    u_vfx_color: i32,
    u_sky_inv_vp: i32,
    u_sky_sun: i32,
    u_sky_bt: i32,
    u_hud_screen: i32,
    u_hud_use_tex: i32,

    // Stored frame state
    light_vp: Mat4,
    pub gpu_name: String,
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
        let hud_attribs: &[(u32, &str)] = &[(0, "a_pos"), (1, "a_uv"), (2, "a_color")];

        let prog_sky = compile_program(&gl, SKY_VERT, SKY_FRAG, &[], "sky")?;
        let prog_shadow = compile_program(&gl, SHADOW_VERT, SHADOW_FRAG, slab_attribs, "shadow")?;
        let prog_slab = compile_program(&gl, SLAB_VERT, SLAB_FRAG, slab_attribs, "slab")?;
        let prog_entity = compile_program(&gl, ENTITY_VERT, ENTITY_FRAG, ent_attribs, "entity")?;
        let prog_vfx = compile_program(&gl, VFX_VERT, VFX_FRAG, &[(0, "a_pos")], "vfx")?;
        let prog_hud = compile_program(&gl, HUD_VERT, HUD_FRAG, hud_attribs, "hud")?;

        bind_ubo(&gl, prog_shadow, "FrameUniforms", 0);
        bind_ubo(&gl, prog_slab, "FrameUniforms", 0);
        bind_ubo(&gl, prog_slab, "LightUniforms", 1);
        bind_ubo(&gl, prog_entity, "FrameUniforms", 0);
        bind_ubo(&gl, prog_entity, "LightUniforms", 1);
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

        // Shadow map FBO (1024x1024 hardware PCF depth texture)
        let mut shadow_fbo = 0;
        let mut shadow_tex = 0;
        unsafe {
            glGenTextures(1, &mut shadow_tex);
            glBindTexture(GL_TEXTURE_2D, shadow_tex);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_DEPTH_COMPONENT24 as i32, SHADOW_RES, SHADOW_RES, 0, GL_DEPTH_COMPONENT, GL_UNSIGNED_INT, std::ptr::null());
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
                eprintln!("[GL WARN] Shadow FBO incomplete: 0x{fb_status:X}");
            }
            (gl.glBindFramebuffer)(GL_FRAMEBUFFER, 0);
        }

        // Procedural packed concrete texture (512x512 RGBA8)
        let pack = gen_concrete_pack_tex(512, 0x2026_1222_51AB);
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

        // Procedural crisp bitmap stencil font atlas
        let font = gen_stencil_font_atlas();
        let mut font_tex = 0;
        unsafe {
            glGenTextures(1, &mut font_tex);
            glBindTexture(GL_TEXTURE_2D, font_tex);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8 as i32, font.width as i32, font.height as i32, 0, GL_RGBA, GL_UNSIGNED_BYTE, font.pixels.as_ptr() as *const c_void);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        }

        // Instanced brutalist slab mesh + instance VBO
        let slab_mesh = upload_mesh(&gl, &gen_chamfered_slab_mesh(0.025));
        let mut slab_inst_vbo = 0;
        unsafe {
            (gl.glBindVertexArray)(slab_mesh.vao);
            (gl.glGenBuffers)(1, &mut slab_inst_vbo);
            (gl.glBindBuffer)(GL_ARRAY_BUFFER, slab_inst_vbo);
            (gl.glBufferData)(GL_ARRAY_BUFFER, (MAX_SLAB_INSTANCES * std::mem::size_of::<SlabInstance>()) as isize, std::ptr::null(), GL_DYNAMIC_DRAW);
            let st = std::mem::size_of::<SlabInstance>() as i32;
            // mat4 a_model at locations 3..6
            for col in 0..4u32 {
                let loc = 3 + col;
                (gl.glEnableVertexAttribArray)(loc);
                (gl.glVertexAttribPointer)(loc, 4, GL_FLOAT, GL_FALSE, st, (col as usize * 16) as *const c_void);
                (gl.glVertexAttribDivisor)(loc, 1);
            }
            // vec4 a_slab_state at 7
            (gl.glEnableVertexAttribArray)(7);
            (gl.glVertexAttribPointer)(7, 4, GL_FLOAT, GL_FALSE, st, 64 as *const c_void);
            (gl.glVertexAttribDivisor)(7, 1);
            // vec4 a_albedo_tint at 8
            (gl.glEnableVertexAttribArray)(8);
            (gl.glVertexAttribPointer)(8, 4, GL_FLOAT, GL_FALSE, st, 80 as *const c_void);
            (gl.glVertexAttribDivisor)(8, 1);
            // vec4 a_tri_offset at 9
            (gl.glEnableVertexAttribArray)(9);
            (gl.glVertexAttribPointer)(9, 4, GL_FLOAT, GL_FALSE, st, 96 as *const c_void);
            (gl.glVertexAttribDivisor)(9, 1);
            (gl.glBindVertexArray)(0);
        }

        let cube_mesh = upload_mesh(&gl, &gen_unit_cube_mesh());
        let (rf, rc) = gen_revolver_meshes();
        let revolver_frame = upload_mesh(&gl, &rf);
        let revolver_cyl = upload_mesh(&gl, &rc);
        let relay_mesh = upload_mesh(&gl, &gen_core_relay_mesh());
        let drone_mesh = upload_mesh(&gl, &gen_drone_mesh());
        let stalker_mesh = upload_mesh(&gl, &gen_stalker_mesh());
        let rubble_mesh = upload_mesh(&gl, &gen_rubble_chunk_mesh(0));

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
            (gl.glBindVertexArray)(0);
        }

        let u_ent_model = uloc(&gl, prog_entity, "u_model");
        let u_ent_color = uloc(&gl, prog_entity, "u_color");
        let u_ent_emissive = uloc(&gl, prog_entity, "u_emissive");
        let u_ent_metallic = uloc(&gl, prog_entity, "u_metallic");
        let u_vfx_model = uloc(&gl, prog_vfx, "u_model");
        let u_vfx_color = uloc(&gl, prog_vfx, "u_color");
        let u_sky_inv_vp = uloc(&gl, prog_sky, "u_cam_fwd");
        let u_sky_sun = uloc(&gl, prog_sky, "u_sun_dir");
        let u_sky_bt = uloc(&gl, prog_sky, "u_bullet_time");
        let u_hud_screen = uloc(&gl, prog_hud, "u_screen");
        let u_hud_use_tex = uloc(&gl, prog_hud, "u_use_tex");
        let u_slab_shadow_texel = uloc(&gl, prog_slab, "u_shadow_texel");
        let u_slab_concrete = uloc(&gl, prog_slab, "u_concrete_pack");
        let u_slab_shadow = uloc(&gl, prog_slab, "u_shadow_map");
        let u_hud_font = uloc(&gl, prog_hud, "u_font");

        unsafe {
            glEnable(GL_DEPTH_TEST);
            glEnable(GL_CULL_FACE);
            glCullFace(GL_BACK);
            glDepthFunc(GL_LEQUAL as u32);
            (gl.glUseProgram)(prog_slab);
            (gl.glUniform1i)(u_slab_concrete, 0);
            (gl.glUniform1i)(u_slab_shadow, 1);
            (gl.glUniform2f)(u_slab_shadow_texel, 1.0 / SHADOW_RES as f32, 1.0 / SHADOW_RES as f32);
            (gl.glUseProgram)(prog_hud);
            (gl.glUniform1i)(u_hud_font, 0);
        }

        Ok(Self {
            gl, w, h,
            prog_sky, prog_shadow, prog_slab, prog_entity, prog_vfx, prog_hud,
            ubo_frame, ubo_light,
            shadow_fbo, shadow_tex, concrete_tex, font_tex,
            slab_mesh, slab_inst_vbo, cube_mesh,
            revolver_frame, revolver_cyl, relay_mesh, drone_mesh, stalker_mesh, rubble_mesh,
            sky_vao,
            hud_vao, hud_vbo, hud_verts: Vec::with_capacity(2048),
            present_buf: Vec::new(),
            u_ent_model, u_ent_color, u_ent_emissive, u_ent_metallic,
            u_vfx_model, u_vfx_color,
            u_sky_inv_vp, u_sky_sun, u_sky_bt,
            u_hud_screen, u_hud_use_tex,
            light_vp: Mat4::IDENTITY,
            gpu_name,
        })
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        self.w = w.max(1);
        self.h = h.max(1);
    }

    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }

    /// Uploads frame/light UBOs and renders the 1024x1024 directional shadow map for brutalist slabs.
    pub fn begin_frame(&mut self, view: &FrameView, lights: &[PointLight], slabs: &[SlabInstance]) {
        // Center shadow frustum near camera Y (with vertical sun guard)
        let focus = Vec3::new(0.0, view.cam_pos.y.max(0.0) * 0.25 + 2.0, 0.0);
        let up = if view.sun_dir.y.abs() > 0.98 { Vec3::Z } else { Vec3::Y };
        let light_pos = focus + view.sun_dir * 42.0;
        let light_view = Mat4::look_at_rh(light_pos, focus, up);
        let light_proj = Mat4::ortho_rh(-29.0, 29.0, -29.0, 29.0, 6.0, 88.0);
        self.light_vp = light_proj.mul(light_view);

        let fu = FrameUniforms {
            view_proj: view.view_proj,
            light_vp: self.light_vp,
            cam_pos: [view.cam_pos.x, view.cam_pos.y, view.cam_pos.z, 1.0],
            sun_dir_time: [view.sun_dir.x, view.sun_dir.y, view.sun_dir.z, view.elapsed_s],
            fog_params: [0.43, 0.48, 0.54, 0.014],
            fx_params: [view.bullet_time, view.shaft_floor_y, 0.045, view.exposure],
        };

        let mut lu = LightUniforms {
            pos_rad: [[0.0; 4]; MAX_POINT_LIGHTS],
            col_int: [[0.0; 4]; MAX_POINT_LIGHTS],
            count: [lights.len().min(MAX_POINT_LIGHTS) as i32, 0, 0, 0],
        };
        for (i, l) in lights.iter().take(MAX_POINT_LIGHTS).enumerate() {
            lu.pos_rad[i] = l.pos_inv_rad_sq;
            lu.col_int[i] = l.color_intensity;
        }

        let n_slabs = slabs.len().min(MAX_SLAB_INSTANCES);
        unsafe {
            (self.gl.glBindBuffer)(GL_UNIFORM_BUFFER, self.ubo_frame);
            (self.gl.glBufferSubData)(GL_UNIFORM_BUFFER, 0, std::mem::size_of::<FrameUniforms>() as isize, &fu as *const _ as *const c_void);
            (self.gl.glBindBuffer)(GL_UNIFORM_BUFFER, self.ubo_light);
            (self.gl.glBufferSubData)(GL_UNIFORM_BUFFER, 0, std::mem::size_of::<LightUniforms>() as isize, &lu as *const _ as *const c_void);

            if n_slabs > 0 {
                (self.gl.glBindBuffer)(GL_ARRAY_BUFFER, self.slab_inst_vbo);
                (self.gl.glBufferSubData)(GL_ARRAY_BUFFER, 0, (n_slabs * std::mem::size_of::<SlabInstance>()) as isize, slabs.as_ptr() as *const c_void);
            }

            // Pass 1: Shadow Map
            (self.gl.glBindFramebuffer)(GL_FRAMEBUFFER, self.shadow_fbo);
            glViewport(0, 0, SHADOW_RES, SHADOW_RES);
            glClear(GL_DEPTH_BUFFER_BIT);
            glEnable(GL_POLYGON_OFFSET_FILL);
            glPolygonOffset(2.0, 4.0);
            (self.gl.glUseProgram)(self.prog_shadow);
            (self.gl.glBindVertexArray)(self.slab_mesh.vao);
            if n_slabs > 0 {
                (self.gl.glDrawElementsInstanced)(GL_TRIANGLES, self.slab_mesh.index_count, GL_UNSIGNED_SHORT, std::ptr::null(), n_slabs as i32);
            }
            glDisable(GL_POLYGON_OFFSET_FILL);
            (self.gl.glBindFramebuffer)(GL_FRAMEBUFFER, 0);

            // Pass 2: Main Viewport Clear + Sky Dome
            glViewport(0, 0, self.w as i32, self.h as i32);
            glClearColor(0.42, 0.47, 0.53, 1.0);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

            glDepthMask(GL_FALSE);
            glDisable(GL_CULL_FACE);
            (self.gl.glUseProgram)(self.prog_sky);
            (self.gl.glUniform3f)(self.u_sky_inv_vp, view.cam_fwd.x, view.cam_fwd.y, view.cam_fwd.z);
            (self.gl.glUniform3f)(self.u_sky_sun, view.sun_dir.x, view.sun_dir.y, view.sun_dir.z);
            (self.gl.glUniform1f)(self.u_sky_bt, view.bullet_time);
            (self.gl.glBindVertexArray)(self.sky_vao);
            glDrawArrays(GL_TRIANGLES, 0, 3);
            glDepthMask(GL_TRUE);
            glEnable(GL_CULL_FACE);

            // Pass 3: Instanced Brutalist Concrete Slabs
            if n_slabs > 0 {
                (self.gl.glUseProgram)(self.prog_slab);
                (self.gl.glActiveTexture)(GL_TEXTURE0);
                glBindTexture(GL_TEXTURE_2D, self.concrete_tex);
                (self.gl.glActiveTexture)(GL_TEXTURE1);
                glBindTexture(GL_TEXTURE_2D, self.shadow_tex);
                (self.gl.glBindVertexArray)(self.slab_mesh.vao);
                (self.gl.glDrawElementsInstanced)(GL_TRIANGLES, self.slab_mesh.index_count, GL_UNSIGNED_SHORT, std::ptr::null(), n_slabs as i32);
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
    pub fn draw_rubble(&self, draw: &ColorMeshDraw) {
        self.draw_entity_mesh(&self.rubble_mesh, draw);
    }
    pub fn draw_cube(&self, draw: &ColorMeshDraw) {
        self.draw_entity_mesh(&self.cube_mesh, draw);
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

    /// Draws the diegetic first-person heavy revolver + rotating glowing 6-shot cylinder in view space.
    pub fn draw_view_revolver(
        &self,
        cam_pos: Vec3,
        yaw: f32,
        pitch: f32,
        roll: f32,
        sway_x: f32,
        sway_y: f32,
        recoil: f32,
        heat: f32,
        cyl_angle: f32,
        reload_t: f32,
        kick_t: f32,
    ) {
        let cam_rot = Quat::from_euler_yxz(yaw, pitch, roll);
        let tilt = reload_t * 0.85;
        let kick_drop = kick_t * 0.25;
        let local_offset = Vec3::new(0.24 + sway_x, -0.20 + sway_y - reload_t * 0.14 - kick_drop, -0.44 + recoil * 0.09);
        let recoil_rot = Quat::from_euler_yxz(-tilt * 0.4, recoil * 0.44 - reload_t * 0.72, tilt * 0.9);
        let world_pos = cam_pos + cam_rot.rotate(local_offset);
        let world_rot = cam_rot.mul(recoil_rot);
        let frame_model = Mat4::from_trs(world_pos, world_rot, Vec3::ONE);

        // Clear depth so viewmodel never clips into brutalist walls
        unsafe { glClear(GL_DEPTH_BUFFER_BIT); }

        self.draw_entity_mesh(&self.revolver_frame, &ColorMeshDraw {
            model: frame_model,
            color: Vec3::new(0.08, 0.09, 0.11),
            emissive: Vec3::new(heat * 0.10, heat * 0.025, 0.0),
            metallic: 0.78,
        });

        let cyl_spin = Quat::from_axis_angle(Vec3::Z, cyl_angle);
        let cyl_local = Vec3::new(if reload_t > 0.15 { -0.055 * (reload_t * 1.4).min(1.0) } else { 0.0 }, 0.008, -0.042);
        let cyl_pos = world_pos + world_rot.rotate(cyl_local);
        let cyl_model = Mat4::from_trs(cyl_pos, world_rot.mul(cyl_spin), Vec3::ONE);
        let heat_glow = (heat * heat * 2.1).min(2.6);
        let emissive = if heat >= 0.55 {
            Vec3::new(0.95 * heat_glow, 0.24 * heat_glow, 0.02)
        } else {
            Vec3::new(0.55 * heat_glow, 0.22 * heat_glow, 0.01)
        };
        self.draw_entity_mesh(&self.revolver_cyl, &ColorMeshDraw {
            model: cyl_model,
            color: Vec3::new(0.72, 0.50, 0.20),
            emissive,
            metallic: 0.88,
        });

        // Sleek angled hydraulic kick boot sweeping in from lower-left (never obscures reticle!)
        if kick_t > 0.02 {
            let boot_local = Vec3::new(-0.24 + kick_t * 0.08, -0.34 + kick_t * 0.16, -0.48 - kick_t * 0.22);
            let boot_rot = cam_rot.mul(Quat::from_euler_yxz(-0.22, 0.35 + kick_t * 0.25, -0.28));
            let boot_model = Mat4::from_trs(cam_pos + cam_rot.rotate(boot_local), boot_rot, Vec3::new(0.11, 0.08, 0.28));
            self.draw_entity_mesh(&self.cube_mesh, &ColorMeshDraw {
                model: boot_model,
                color: Vec3::new(0.12, 0.14, 0.17),
                emissive: Vec3::new(0.04, 0.72 * kick_t, 1.05 * kick_t),
                metallic: 0.85,
            });
            // Glowing cyan toe shock pad
            let pad_local = boot_local + Vec3::new(0.0, 0.0, -0.14);
            let pad_model = Mat4::from_trs(cam_pos + cam_rot.rotate(pad_local), boot_rot, Vec3::new(0.125, 0.065, 0.05));
            self.draw_entity_mesh(&self.cube_mesh, &ColorMeshDraw {
                model: pad_model,
                color: Vec3::new(0.12, 0.80, 0.96),
                emissive: Vec3::new(0.10, 1.4 * kick_t, 1.9 * kick_t),
                metallic: 0.4,
            });
        }
    }

    pub fn draw_vfx_boxes(&self, boxes: &[VfxBox], additive: bool) {
        if boxes.is_empty() { return; }
        unsafe {
            glEnable(GL_BLEND);
            if additive {
                glBlendFunc(GL_SRC_ALPHA, GL_ONE);
            } else {
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            }
            glDepthMask(GL_FALSE);
            (self.gl.glUseProgram)(self.prog_vfx);
            (self.gl.glBindVertexArray)(self.cube_mesh.vao);
            for b in boxes {
                let m = Mat4::from_trs(b.pos, b.rot, b.scale);
                (self.gl.glUniformMatrix4fv)(self.u_vfx_model, 1, GL_FALSE, m.to_cols_array().as_ptr());
                (self.gl.glUniform4f)(self.u_vfx_color, b.color[0], b.color[1], b.color[2], b.color[3]);
                glDrawElements(GL_TRIANGLES, self.cube_mesh.index_count, GL_UNSIGNED_SHORT, std::ptr::null());
            }
            glDepthMask(GL_TRUE);
            glDisable(GL_BLEND);
        }
    }

    pub fn hud_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        if self.hud_verts.len() + 6 > MAX_HUD_VERTS { return; }
        let x2 = x + w;
        let y2 = y + h;
        let push = |v: &mut Vec<HudVert>, px: f32, py: f32| {
            v.push(HudVert { pos: [px, py], uv: [0.0, 0.0], color });
        };
        push(&mut self.hud_verts, x, y);
        push(&mut self.hud_verts, x2, y);
        push(&mut self.hud_verts, x2, y2);
        push(&mut self.hud_verts, x, y);
        push(&mut self.hud_verts, x2, y2);
        push(&mut self.hud_verts, x, y2);
    }

    pub fn hud_text(&mut self, x: f32, y: f32, scale: f32, color: [f32; 4], text: &str) {
        self.flush_hud_colored();
        let mut verts = Vec::with_capacity(text.len() * 6);
        let cw = FONT_GLYPH_W as f32 * scale;
        let ch = FONT_GLYPH_H as f32 * scale;
        let inv_cols = 1.0 / FONT_COLS as f32;
        let inv_rows = 1.0 / FONT_ROWS as f32;
        let mut cx = x;
        for b in text.bytes() {
            let g = if (32..=127).contains(&b) { (b - 32) as u32 } else { 0 };
            let col = g % FONT_COLS;
            let row = g / FONT_COLS;
            let u0 = col as f32 * inv_cols;
            let v0 = row as f32 * inv_rows;
            let u1 = u0 + inv_cols;
            let v1 = v0 + inv_rows;
            let x2 = cx + cw;
            let y2 = y + ch;
            verts.push(HudVert { pos: [cx, y], uv: [u0, v0], color });
            verts.push(HudVert { pos: [x2, y], uv: [u1, v0], color });
            verts.push(HudVert { pos: [x2, y2], uv: [u1, v1], color });
            verts.push(HudVert { pos: [cx, y], uv: [u0, v0], color });
            verts.push(HudVert { pos: [x2, y2], uv: [u1, v1], color });
            verts.push(HudVert { pos: [cx, y2], uv: [u0, v1], color });
            cx += cw * 0.78;
        }
        self.draw_hud_batch(&verts, true);
    }

    pub fn hud_text_centered(&mut self, cx: f32, y: f32, scale: f32, color: [f32; 4], text: &str) {
        let w = text.len() as f32 * FONT_GLYPH_W as f32 * scale * 0.78;
        self.hud_text(cx - w * 0.5, y, scale, color, text);
    }

    pub fn flush_hud_colored(&mut self) {
        if self.hud_verts.is_empty() { return; }
        let copy = std::mem::take(&mut self.hud_verts);
        self.draw_hud_batch(&copy, false);
    }

    fn draw_hud_batch(&self, verts: &[HudVert], use_tex: bool) {
        let count = verts.len().min(MAX_HUD_VERTS);
        if count == 0 { return; }
        unsafe {
            glDisable(GL_DEPTH_TEST);
            glDisable(GL_CULL_FACE);
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            (self.gl.glUseProgram)(self.prog_hud);
            (self.gl.glUniform2f)(self.u_hud_screen, self.w as f32, self.h as f32);
            (self.gl.glUniform1i)(self.u_hud_use_tex, if use_tex { 1 } else { 0 });
            if use_tex {
                (self.gl.glActiveTexture)(GL_TEXTURE0);
                glBindTexture(GL_TEXTURE_2D, self.font_tex);
            }
            (self.gl.glBindVertexArray)(self.hud_vao);
            (self.gl.glBindBuffer)(GL_ARRAY_BUFFER, self.hud_vbo);
            (self.gl.glBufferData)(GL_ARRAY_BUFFER, (MAX_HUD_VERTS * std::mem::size_of::<HudVert>()) as isize, std::ptr::null(), GL_STREAM_DRAW);
            (self.gl.glBufferSubData)(GL_ARRAY_BUFFER, 0, (count * std::mem::size_of::<HudVert>()) as isize, verts.as_ptr() as *const c_void);
            glDrawArrays(GL_TRIANGLES, 0, count as i32);
            glDisable(GL_BLEND);
            glEnable(GL_CULL_FACE);
            glEnable(GL_DEPTH_TEST);
        }
    }

    pub fn end_frame(&mut self) {
        self.flush_hud_colored();
    }

    /// Reads the rendered GL_BACK framebuffer as bottom-up BGRA32 (zero-flip for Windows DIB).
    pub fn read_backbuffer_bgra(&mut self) -> (u32, u32, &[u8]) {
        const GL_BGRA: u32 = 0x80E1;
        let need = (self.w as usize) * (self.h as usize) * 4;
        if self.present_buf.len() != need {
            self.present_buf.resize(need, 0);
        }
        unsafe {
            glReadBuffer(GL_BACK_BUF);
            glPixelStorei(GL_PACK_ALIGNMENT, 4);
            glReadPixels(
                0,
                0,
                self.w as i32,
                self.h as i32,
                GL_BGRA,
                GL_UNSIGNED_BYTE,
                self.present_buf.as_mut_ptr() as *mut c_void,
            );
        }
        (self.w, self.h, &self.present_buf)
    }

    pub fn capture_png<P: AsRef<Path>>(&self, path: P) -> Result<f32, String> {
        let mut buf = vec![0u8; (self.w * self.h * 3) as usize];
        let err = unsafe {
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
// GLSL 330 CORE SHADERS (from Google AI Studio Skeleton + Sky/Entity/HUD)
// =========================================================================

const SKY_VERT: &str = r#"#version 140
out vec2 v_uv;
void main() {
    vec2 p = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);
    v_uv = p;
    gl_Position = vec4(p, 0.9999, 1.0);
}
"#;

const SKY_FRAG: &str = r#"#version 140
in vec2 v_uv;
uniform vec3 u_cam_fwd;
uniform vec3 u_sun_dir;
uniform float u_bullet_time;
out vec4 o_color;
void main() {
    float pitch = clamp(u_cam_fwd.y + v_uv.y * 0.55, -1.0, 1.0);
    vec3 abyss = vec3(0.06, 0.08, 0.12);
    vec3 horizon = vec3(0.56, 0.60, 0.65);
    vec3 zenith = vec3(0.76, 0.80, 0.84);
    vec3 col = (pitch >= 0.0)
        ? mix(horizon, zenith, pow(max(pitch, 1e-5), 0.55))
        : mix(horizon, abyss, pow(max(-pitch, 1e-5), 0.70));
    vec3 approx_dir = normalize(u_cam_fwd + vec3(v_uv.x * 0.45, v_uv.y * 0.45, 0.0));
    float sun = pow(max(dot(approx_dir, normalize(u_sun_dir)), 1e-5), 14.0) * 0.42;
    col += vec3(1.0, 0.94, 0.82) * sun;
    col = mix(col, mix(col, vec3(0.24, 0.46, 0.56), 0.45), u_bullet_time);
    o_color = vec4(col, 1.0);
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

out vec4 o_color;

const vec3 COL_VERMILION = vec3(0.84, 0.055, 0.025);
const vec3 COL_BRASS = vec3(0.92, 0.39, 0.025);
const vec3 COL_CYAN = vec3(0.02, 0.48, 0.68);
const vec3 COL_SUN_ALAB = vec3(1.16, 1.10, 0.98);
const vec3 COL_SKY_HEMI = vec3(0.28, 0.34, 0.42);
const vec3 COL_GROUND_HEMI = vec3(0.06, 0.06, 0.07);

float sample_shadow_pcf4(vec4 sp) {
    vec3 proj = sp.xyz / sp.w * 0.5 + 0.5;
    if (proj.z >= 1.0 || proj.x <= 0.0 || proj.x >= 1.0 || proj.y <= 0.0 || proj.y >= 1.0) {
        return 1.0;
    }
    vec2 o = u_shadow_texel * 0.9;
    float s = 0.0;
    s += texture(u_shadow_map, vec3(proj.xy + vec2(-o.x, -o.y), proj.z));
    s += texture(u_shadow_map, vec3(proj.xy + vec2( o.x, -o.y), proj.z));
    s += texture(u_shadow_map, vec3(proj.xy + vec2(-o.x,  o.y), proj.z));
    s += texture(u_shadow_map, vec3(proj.xy + vec2( o.x,  o.y), proj.z));
    return s * 0.25;
}

vec3 aces_approx(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

void main() {
    vec3 N = normalize(v_world_nrm);
    vec3 V = normalize(u_cam_pos.xyz - v_world_pos);
    vec3 L = normalize(u_sun_dir_time.xyz);

    vec3 tw = abs(normalize(v_tri_nrm));
    tw = tw * tw; tw = tw * tw;
    tw /= max(tw.x + tw.y + tw.z, 1e-5);
    vec4 tex = texture(u_concrete_pack, v_tri_pos.yz) * tw.x
             + texture(u_concrete_pack, v_tri_pos.xz) * tw.y
             + texture(u_concrete_pack, v_tri_pos.xy) * tw.z;

    vec3 albedo = v_albedo_tint.rgb * mix(0.75, 1.14, tex.r);
    float band = v_slab_state.z * step(0.80, fract(v_world_pos.y * 0.34)) * (1.0 - abs(v_world_nrm.y));
    albedo = mix(albedo, COL_VERMILION * 0.90, band * 0.92);

    float rough = clamp(tex.a + v_albedo_tint.a, 0.25, 0.98);
    float spec_exp = mix(44.0, 6.0, rough);
    float ao = mix(0.38, 1.0, v_ao * tex.g);

    float ndotl = max(dot(N, L), 0.0);
    float shadow = (ndotl > 0.0) ? sample_shadow_pcf4(v_shadow_pos) : 0.0;
    vec3 H_sun = normalize(L + V);
    float spec_sun = pow(max(dot(N, H_sun), 1e-5), spec_exp) * (1.0 - rough) * 0.36;
    vec3 hemi = mix(COL_GROUND_HEMI, COL_SKY_HEMI, N.y * 0.5 + 0.5);
    vec3 lit = hemi * albedo * ao + (albedo * ndotl + vec3(spec_sun)) * COL_SUN_ALAB * (0.08 + 0.92 * shadow);

    int n_lights = min(u_light_count.x, MAX_POINT_LIGHTS);
    for (int i = 0; i < n_lights; ++i) {
        vec3 to_l = u_light_pos_rad[i].xyz - v_world_pos;
        float d2 = dot(to_l, to_l);
        float att = clamp(1.0 - d2 * u_light_pos_rad[i].w, 0.0, 1.0);
        att *= att;
        if (att > 0.001) {
            vec3 ld = to_l * inversesqrt(max(d2, 1e-5));
            float nl = max(dot(N, ld), 0.0);
            vec3 lh = normalize(ld + V);
            float sp = pow(max(dot(N, lh), 1e-5), spec_exp) * (1.0 - rough) * 0.42;
            lit += (albedo * nl + vec3(sp)) * u_light_col_int[i].rgb * (u_light_col_int[i].w * att);
        }
    }

    float frac = v_slab_state.x;
    float stress = v_slab_state.y;
    if (frac > 0.005 || stress > 0.005) {
        float pulse = 0.78 + 0.22 * sin(u_sun_dir_time.w * 11.0 + v_world_pos.y * 2.0);
        float width = mix(0.035, 0.30, frac) + stress * 0.05;
        float crack = 1.0 - smoothstep(width * 0.28, width, tex.b);
        float hot_core = 1.0 - smoothstep(0.0, width * 0.35, tex.b);
        vec3 crack_col = mix(COL_VERMILION, COL_BRASS, hot_core * frac);
        float gain = (frac * 3.8 + stress * 0.9) * pulse;
        lit = mix(lit, lit * 0.22, crack * frac);
        lit += crack_col * (crack * gain);
    }

    float dist = length(u_cam_pos.xyz - v_world_pos);
    float fog_dist = 1.0 - exp(-(dist * u_fog_params.a) * (dist * u_fog_params.a));
    float pit_depth = max(u_fx_params.y - v_world_pos.y, 0.0);
    float fog_pit = 1.0 - exp(-pit_depth * 0.095);
    float fog = clamp(max(fog_dist, fog_pit), 0.0, 0.95);
    vec3 fog_col = vec3(0.36, 0.42, 0.49);
    lit = mix(lit, fog_col, fog);

    float bt = u_fx_params.x;
    if (bt > 0.001) {
        float luma = dot(lit, vec3(0.2126, 0.7152, 0.0722));
        vec3 cool = mix(vec3(luma), lit, 0.55) + COL_CYAN * (0.06 * bt);
        lit = mix(lit, cool, bt * 0.70);
    }
    vec3 mapped = aces_approx(lit * u_fx_params.w);
    o_color = vec4(pow(max(mapped, vec3(1e-5)), vec3(1.0 / 2.2)), 1.0);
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
out float v_ao;
void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    v_world_pos = wp.xyz;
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
vec3 aces_approx(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
void main() {
    vec3 N = normalize(v_world_nrm);
    vec3 V = normalize(u_cam_pos.xyz - v_world_pos);
    vec3 L = normalize(u_sun_dir_time.xyz);
    float ndl = max(dot(N, L), 0.0);
    vec3 H = normalize(L + V);
    float spec = pow(max(dot(N, H), 1e-5), mix(18.0, 64.0, u_metallic)) * (0.28 + 0.65 * u_metallic);
    float rim = pow(max(1.0 - max(dot(N, V), 0.0), 1e-5), 3.0) * 0.35;
    vec3 hemi = mix(vec3(0.11, 0.11, 0.11), vec3(0.38, 0.44, 0.52), N.y * 0.5 + 0.5);
    vec3 lit = (hemi * v_ao + vec3(1.20, 1.12, 0.98) * ndl) * u_color + vec3(1.0, 0.96, 0.90) * spec + vec3(0.55, 0.68, 0.78) * rim;
    int nl = min(u_light_count.x, MAX_POINT_LIGHTS);
    for (int i = 0; i < nl; ++i) {
        vec3 tl = u_light_pos_rad[i].xyz - v_world_pos;
        float d2 = dot(tl, tl);
        float att = clamp(1.0 - d2 * u_light_pos_rad[i].w, 0.0, 1.0);
        att *= att;
        lit += u_color * max(dot(N, tl * inversesqrt(max(d2, 1e-5))), 0.0) * u_light_col_int[i].rgb * (u_light_col_int[i].w * att);
    }
    lit += u_emissive;
    float dist = length(u_cam_pos.xyz - v_world_pos);
    float fog = clamp(1.0 - exp(-(dist * u_fog_params.a * 0.7) * (dist * u_fog_params.a * 0.7)), 0.0, 0.75);
    vec3 fog_col = vec3(0.36, 0.42, 0.49);
    lit = mix(lit, fog_col, fog);
    float bt = u_fx_params.x;
    if (bt > 0.001) {
        float luma = dot(lit, vec3(0.2126, 0.7152, 0.0722));
        vec3 cool = mix(vec3(luma), lit, 0.62) + vec3(0.02, 0.48, 0.68) * (0.05 * bt);
        lit = mix(lit, cool, bt * 0.65);
    }
    vec3 mapped = aces_approx(lit * u_fx_params.w);
    o_color = vec4(pow(max(mapped, vec3(1e-5)), vec3(1.0 / 2.2)), 1.0);
}
"#;

const VFX_VERT: &str = r#"#version 140
in vec3 a_pos;
layout(std140) uniform FrameUniforms {
    mat4 u_view_proj;
    mat4 u_light_vp;
    vec4 u_cam_pos;
    vec4 u_sun_dir_time;
    vec4 u_fog_params;
    vec4 u_fx_params;
};
uniform mat4 u_model;
void main() {
    gl_Position = u_view_proj * (u_model * vec4(a_pos, 1.0));
}
"#;

const VFX_FRAG: &str = r#"#version 140
uniform vec4 u_color;
out vec4 o_color;
void main() {
    o_color = u_color;
}
"#;

const HUD_VERT: &str = r#"#version 140
in vec2 a_pos;
in vec2 a_uv;
in vec4 a_color;
uniform vec2 u_screen;
out vec2 v_uv;
out vec4 v_color;
void main() {
    vec2 ndc = (a_pos / u_screen) * 2.0 - 1.0;
    gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
    v_uv = a_uv;
    v_color = a_color;
}
"#;

const HUD_FRAG: &str = r#"#version 140
in vec2 v_uv;
in vec4 v_color;
uniform sampler2D u_font;
uniform int u_use_tex;
out vec4 o_color;
void main() {
    if (u_use_tex == 1) {
        float a = texture(u_font, v_uv).a;
        o_color = vec4(v_color.rgb, v_color.a * a);
    } else {
        o_color = v_color;
    }
}
"#;
