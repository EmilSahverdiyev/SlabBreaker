use std::ffi::CString;
use crate::gl33::{
    Gl33, GL_COMPILE_STATUS, GL_FRAGMENT_SHADER, GL_LINK_STATUS, GL_VERTEX_SHADER,
};

pub fn compile_program(
    gl: &Gl33,
    vs_src: &str,
    fs_src: &str,
    attribs: &[(u32, &str)],
    label: &str,
) -> Result<u32, String> {
    let vs = compile_shader(gl, GL_VERTEX_SHADER, vs_src, &format!("{label}.vert"))?;
    let fs = compile_shader(gl, GL_FRAGMENT_SHADER, fs_src, &format!("{label}.frag"))?;
    unsafe {
        let prog = (gl.glCreateProgram)();
        (gl.glAttachShader)(prog, vs);
        (gl.glAttachShader)(prog, fs);
        for &(loc, name) in attribs {
            let cn = CString::new(name).unwrap();
            (gl.glBindAttribLocation)(prog, loc, cn.as_ptr());
        }
        let frag_out = CString::new("o_color").unwrap();
        (gl.glBindFragDataLocation)(prog, 0, frag_out.as_ptr());
        (gl.glLinkProgram)(prog);
        let mut ok = 0i32;
        (gl.glGetProgramiv)(prog, GL_LINK_STATUS, &mut ok);
        (gl.glDeleteShader)(vs);
        (gl.glDeleteShader)(fs);
        if ok == 0 {
            let mut log = [0i8; 2048];
            let mut len = 0i32;
            (gl.glGetProgramInfoLog)(prog, 2048, &mut len, log.as_mut_ptr());
            let s = String::from_utf8_lossy(std::slice::from_raw_parts(log.as_ptr() as *const u8, len.max(0) as usize));
            return Err(format!("Link error ({label}): {s}"));
        }
        Ok(prog)
    }
}

fn compile_shader(gl: &Gl33, ty: u32, src: &str, label: &str) -> Result<u32, String> {
    let csrc = CString::new(src).unwrap();
    let ptr = csrc.as_ptr();
    unsafe {
        let sh = (gl.glCreateShader)(ty);
        (gl.glShaderSource)(sh, 1, &ptr, std::ptr::null());
        (gl.glCompileShader)(sh);
        let mut ok = 0i32;
        (gl.glGetShaderiv)(sh, GL_COMPILE_STATUS, &mut ok);
        if ok == 0 {
            let mut log = [0i8; 2048];
            let mut len = 0i32;
            (gl.glGetShaderInfoLog)(sh, 2048, &mut len, log.as_mut_ptr());
            let s = String::from_utf8_lossy(std::slice::from_raw_parts(log.as_ptr() as *const u8, len.max(0) as usize));
            (gl.glDeleteShader)(sh);
            return Err(format!("Shader compile error ({label}): {s}"));
        }
        Ok(sh)
    }
}

pub fn bind_ubo(gl: &Gl33, prog: u32, name: &str, binding: u32) {
    let cn = CString::new(name).unwrap();
    unsafe {
        let idx = (gl.glGetUniformBlockIndex)(prog, cn.as_ptr());
        if idx != u32::MAX {
            (gl.glUniformBlockBinding)(prog, idx, binding);
        }
    }
}

pub fn uloc(gl: &Gl33, prog: u32, name: &str) -> i32 {
    let cn = CString::new(name).unwrap();
    unsafe { (gl.glGetUniformLocation)(prog, cn.as_ptr()) }
}
