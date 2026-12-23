#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::CString;
use std::os::raw::c_void;

pub const GL_DEPTH_BUFFER_BIT: u32 = 0x0100;
pub const GL_COLOR_BUFFER_BIT: u32 = 0x4000;
pub const GL_TRIANGLES: u32 = 0x0004;
pub const GL_UNSIGNED_SHORT: u32 = 0x1403;
pub const GL_UNSIGNED_INT: u32 = 0x1405;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_FLOAT: u32 = 0x1406;
pub const GL_HALF_FLOAT: u32 = 0x140B;
pub const GL_FALSE: u8 = 0;
pub const GL_TRUE: u8 = 1;

pub const GL_DEPTH_TEST: u32 = 0x0B71;
pub const GL_CULL_FACE: u32 = 0x0B44;
pub const GL_BACK: u32 = 0x0405;
pub const GL_BLEND: u32 = 0x0BE2;
pub const GL_SRC_ALPHA: u32 = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
pub const GL_ONE: u32 = 1;
pub const GL_POLYGON_OFFSET_FILL: u32 = 0x8037;

pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_TEXTURE0: u32 = 0x84C0;
pub const GL_TEXTURE1: u32 = 0x84C1;
pub const GL_TEXTURE2: u32 = 0x84C2;
pub const GL_TEXTURE3: u32 = 0x84C3;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_RGB: u32 = 0x1907;
pub const GL_RGBA8: u32 = 0x8058;
pub const GL_RGBA16F: u32 = 0x881A;
pub const GL_R11F_G11F_B10F: u32 = 0x8C3A;
pub const GL_UNSIGNED_INT_10F_11F_11F_REV: u32 = 0x8C3B;
pub const GL_BGRA: u32 = 0x80E1;
pub const GL_PIXEL_PACK_BUFFER: u32 = 0x88EB;
pub const GL_STREAM_READ: u32 = 0x88E1;
pub const GL_READ_ONLY: u32 = 0x88B8;
pub const GL_DEPTH_COMPONENT: u32 = 0x1902;
pub const GL_DEPTH_COMPONENT24: u32 = 0x81A6;
pub const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const GL_TEXTURE_WRAP_S: u32 = 0x2802;
pub const GL_TEXTURE_WRAP_T: u32 = 0x2803;
pub const GL_REPEAT: i32 = 0x2901;
pub const GL_CLAMP_TO_EDGE: i32 = 0x812F;
pub const GL_CLAMP_TO_BORDER: i32 = 0x812D;
pub const GL_LINEAR: i32 = 0x2601;
pub const GL_NEAREST: i32 = 0x2600;
pub const GL_LINEAR_MIPMAP_LINEAR: i32 = 0x2703;
pub const GL_TEXTURE_COMPARE_MODE: u32 = 0x884C;
pub const GL_COMPARE_REF_TO_TEXTURE: i32 = 0x884E;
pub const GL_TEXTURE_COMPARE_FUNC: u32 = 0x884D;
pub const GL_LEQUAL: i32 = 0x0203;
pub const GL_TEXTURE_BORDER_COLOR: u32 = 0x1004;

pub const GL_ARRAY_BUFFER: u32 = 0x8892;
pub const GL_ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
pub const GL_UNIFORM_BUFFER: u32 = 0x8A11;
pub const GL_STATIC_DRAW: u32 = 0x88E4;
pub const GL_DYNAMIC_DRAW: u32 = 0x88E8;
pub const GL_STREAM_DRAW: u32 = 0x88E0;

pub const GL_VERTEX_SHADER: u32 = 0x8B31;
pub const GL_FRAGMENT_SHADER: u32 = 0x8B30;
pub const GL_COMPILE_STATUS: u32 = 0x8B81;
pub const GL_LINK_STATUS: u32 = 0x8B82;

pub const GL_FRAMEBUFFER: u32 = 0x8D40;
pub const GL_RENDERBUFFER: u32 = 0x8D41;
pub const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
pub const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
pub const GL_DEPTH_ATTACHMENT: u32 = 0x8D00;
pub const GL_NONE: u32 = 0;
pub const GL_BACK_BUF: u32 = 0x0405;
pub const GL_PACK_ALIGNMENT: u32 = 0x0D05;
pub const GL_RENDERER: u32 = 0x1F01;
pub const GL_VERSION: u32 = 0x1F02;

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetModuleHandleA(lpModuleName: *const i8) -> isize;
    fn GetProcAddress(hModule: isize, lpProcName: *const i8) -> *mut c_void;
}

#[link(name = "opengl32", kind = "raw-dylib")]
extern "system" {
    pub fn glViewport(x: i32, y: i32, w: i32, h: i32);
    pub fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    pub fn glClear(mask: u32);
    pub fn glEnable(cap: u32);
    pub fn glDisable(cap: u32);
    pub fn glCullFace(mode: u32);
    pub fn glBlendFunc(sfactor: u32, dfactor: u32);
    pub fn glDepthMask(flag: u8);
    pub fn glDepthFunc(func: u32);
    pub fn glDepthRange(zNear: f64, zFar: f64);
    pub fn glPolygonOffset(factor: f32, units: f32);
    pub fn glGenTextures(n: i32, textures: *mut u32);
    pub fn glDeleteTextures(n: i32, textures: *const u32);
    pub fn glBindTexture(target: u32, texture: u32);
    pub fn glTexImage2D(target: u32, level: i32, internalformat: i32, w: i32, h: i32, border: i32, format: u32, ty: u32, pixels: *const c_void);
    pub fn glTexParameteri(target: u32, pname: u32, param: i32);
    pub fn glTexParameterfv(target: u32, pname: u32, params: *const f32);
    pub fn glDrawElements(mode: u32, count: i32, ty: u32, indices: *const c_void);
    pub fn glDrawArrays(mode: u32, first: i32, count: i32);
    pub fn glDrawBuffer(buf: u32);
    pub fn glReadBuffer(buf: u32);
    pub fn glPixelStorei(pname: u32, param: i32);
    pub fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, ty: u32, data: *mut c_void);
    pub fn glGetString(name: u32) -> *const u8;
    pub fn glGetError() -> u32;
    pub fn glFinish();
}

fn load_proc(name: &str) -> *mut c_void {
    let cs = CString::new(name).unwrap();
    unsafe {
        let p = crate::win32::wglGetProcAddress(cs.as_ptr());
        if !p.is_null() && p as isize != 1 && p as isize != 2 && p as isize != 3 && p as isize != -1 {
            return p;
        }
        let gl_mod = GetModuleHandleA(b"opengl32.dll\0".as_ptr() as *const i8);
        GetProcAddress(gl_mod, cs.as_ptr())
    }
}

macro_rules! gl_table {
    ($($name:ident : fn($($arg:ty),*) -> $ret:ty;)+) => {
        pub struct Gl33 {
            $(pub $name: unsafe extern "system" fn($($arg),*) -> $ret,)+
        }
        impl Gl33 {
            pub fn load() -> Result<Self, String> {
                Ok(Self {
                    $($name: {
                        let p = load_proc(stringify!($name));
                        if p.is_null() {
                            return Err(format!("Missing GL function: {}", stringify!($name)));
                        }
                        unsafe { std::mem::transmute(p) }
                    },)+
                })
            }
        }
    };
}

gl_table! {
    glActiveTexture: fn(u32) -> ();
    glGenVertexArrays: fn(i32, *mut u32) -> ();
    glBindVertexArray: fn(u32) -> ();
    glGenBuffers: fn(i32, *mut u32) -> ();
    glDeleteBuffers: fn(i32, *const u32) -> ();
    glBindBuffer: fn(u32, u32) -> ();
    glBufferData: fn(u32, isize, *const c_void, u32) -> ();
    glBufferSubData: fn(u32, isize, isize, *const c_void) -> ();
    glMapBuffer: fn(u32, u32) -> *mut c_void;
    glUnmapBuffer: fn(u32) -> u8;
    glBindBufferBase: fn(u32, u32, u32) -> ();
    glEnableVertexAttribArray: fn(u32) -> ();
    glVertexAttribPointer: fn(u32, i32, u32, u8, i32, *const c_void) -> ();
    glVertexAttribDivisor: fn(u32, u32) -> ();
    glDrawElementsInstanced: fn(u32, i32, u32, *const c_void, i32) -> ();
    glCreateShader: fn(u32) -> u32;
    glShaderSource: fn(u32, i32, *const *const i8, *const i32) -> ();
    glCompileShader: fn(u32) -> ();
    glGetShaderiv: fn(u32, u32, *mut i32) -> ();
    glGetShaderInfoLog: fn(u32, i32, *mut i32, *mut i8) -> ();
    glDeleteShader: fn(u32) -> ();
    glCreateProgram: fn() -> u32;
    glAttachShader: fn(u32, u32) -> ();
    glLinkProgram: fn(u32) -> ();
    glBindAttribLocation: fn(u32, u32, *const i8) -> ();
    glBindFragDataLocation: fn(u32, u32, *const i8) -> ();
    glGetProgramiv: fn(u32, u32, *mut i32) -> ();
    glGetProgramInfoLog: fn(u32, i32, *mut i32, *mut i8) -> ();
    glUseProgram: fn(u32) -> ();
    glGetUniformLocation: fn(u32, *const i8) -> i32;
    glGetUniformBlockIndex: fn(u32, *const i8) -> u32;
    glUniformBlockBinding: fn(u32, u32, u32) -> ();
    glUniform1i: fn(i32, i32) -> ();
    glUniform1f: fn(i32, f32) -> ();
    glUniform2f: fn(i32, f32, f32) -> ();
    glUniform3f: fn(i32, f32, f32, f32) -> ();
    glUniform4f: fn(i32, f32, f32, f32, f32) -> ();
    glUniformMatrix4fv: fn(i32, i32, u8, *const f32) -> ();
    glGenerateMipmap: fn(u32) -> ();
    glGenFramebuffers: fn(i32, *mut u32) -> ();
    glDeleteFramebuffers: fn(i32, *const u32) -> ();
    glBindFramebuffer: fn(u32, u32) -> ();
    glFramebufferTexture2D: fn(u32, u32, u32, u32, i32) -> ();
    glCheckFramebufferStatus: fn(u32) -> u32;
    glGenRenderbuffers: fn(i32, *mut u32) -> ();
    glDeleteRenderbuffers: fn(i32, *const u32) -> ();
    glBindRenderbuffer: fn(u32, u32) -> ();
    glRenderbufferStorage: fn(u32, u32, i32, i32) -> ();
    glFramebufferRenderbuffer: fn(u32, u32, u32, u32) -> ();
}
