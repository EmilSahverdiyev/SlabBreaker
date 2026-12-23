#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::CString;
use std::marker::PhantomData;
use std::ptr::{addr_of_mut, null, null_mut};

pub const CS_OWNDC: u32 = 0x0020;
pub const CS_HREDRAW: u32 = 0x0002;
pub const CS_VREDRAW: u32 = 0x0001;
pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const SW_SHOW: i32 = 5;
pub const PM_REMOVE: u32 = 0x0001;

pub const WM_DESTROY: u32 = 0x0002;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_SETFOCUS: u32 = 0x0007;
pub const WM_KILLFOCUS: u32 = 0x0008;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_QUIT: u32 = 0x0012;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_CHAR: u32 = 0x0102;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_SYSKEYUP: u32 = 0x0105;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MBUTTONDOWN: u32 = 0x0207;
pub const WM_MBUTTONUP: u32 = 0x0208;
pub const WM_INPUT: u32 = 0x00FF;
pub const WM_MOUSEMOVE: u32 = 0x0200;

pub const RIM_TYPEMOUSE: u32 = 0;
pub const RID_INPUT: u32 = 0x1000_0003;
pub const RIDEV_INPUTSINK: u32 = 0x0000_0100;

pub const PFD_DRAW_TO_WINDOW: u32 = 0x0000_0004;
pub const PFD_SUPPORT_OPENGL: u32 = 0x0000_0020;
pub const PFD_DOUBLEBUFFER: u32 = 0x0000_0001;
pub const PFD_SWAP_COPY: u32 = 0x0000_0400;
pub const PFD_SUPPORT_COMPOSITION: u32 = 0x0000_8000;
pub const PFD_TYPE_RGBA: u8 = 0;
pub const PFD_MAIN_PLANE: u8 = 0;

pub const WGL_DRAW_TO_WINDOW_ARB: i32 = 0x2001;
pub const WGL_SUPPORT_OPENGL_ARB: i32 = 0x2010;
pub const WGL_DOUBLE_BUFFER_ARB: i32 = 0x2011;
pub const WGL_SWAP_METHOD_ARB: i32 = 0x2007;
pub const WGL_SWAP_COPY_ARB: i32 = 0x2029;
pub const WGL_PIXEL_TYPE_ARB: i32 = 0x2013;
pub const WGL_TYPE_RGBA_ARB: i32 = 0x202B;
pub const WGL_COLOR_BITS_ARB: i32 = 0x2014;
pub const WGL_ALPHA_BITS_ARB: i32 = 0x201B;
pub const WGL_DEPTH_BITS_ARB: i32 = 0x2022;
pub const WGL_STENCIL_BITS_ARB: i32 = 0x2023;
pub const WGL_ACCELERATION_ARB: i32 = 0x2003;
pub const WGL_FULL_ACCELERATION_ARB: i32 = 0x2027;

pub const WGL_CONTEXT_MAJOR_VERSION_ARB: i32 = 0x2091;
pub const WGL_CONTEXT_MINOR_VERSION_ARB: i32 = 0x2092;
pub const WGL_CONTEXT_PROFILE_MASK_ARB: i32 = 0x9126;
pub const WGL_CONTEXT_CORE_PROFILE_BIT_ARB: i32 = 0x0000_0001;

const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

// Common Virtual Keys
pub const VK_BACK: usize = 0x08;
pub const VK_TAB: usize = 0x09;
pub const VK_RETURN: usize = 0x0D;
pub const VK_SHIFT: usize = 0x10;
pub const VK_CONTROL: usize = 0x11;
pub const VK_ESCAPE: usize = 0x1B;
pub const VK_SPACE: usize = 0x20;
pub const VK_LEFT: usize = 0x25;
pub const VK_UP: usize = 0x26;
pub const VK_RIGHT: usize = 0x27;
pub const VK_DOWN: usize = 0x28;
pub const VK_DELETE: usize = 0x2E;
pub const VK_0: usize = b'0' as usize;
pub const VK_1: usize = b'1' as usize;
pub const VK_2: usize = b'2' as usize;
pub const VK_3: usize = b'3' as usize;
pub const VK_4: usize = b'4' as usize;
pub const VK_5: usize = b'5' as usize;
pub const VK_6: usize = b'6' as usize;
pub const VK_7: usize = b'7' as usize;
pub const VK_8: usize = b'8' as usize;
pub const VK_A: usize = b'A' as usize;
pub const VK_B: usize = b'B' as usize;
pub const VK_C: usize = b'C' as usize;
pub const VK_D: usize = b'D' as usize;
pub const VK_E: usize = b'E' as usize;
pub const VK_F: usize = b'F' as usize;
pub const VK_G: usize = b'G' as usize;
pub const VK_H: usize = b'H' as usize;
pub const VK_J: usize = b'J' as usize;
pub const VK_M: usize = b'M' as usize;
pub const VK_P: usize = b'P' as usize;
pub const VK_Q: usize = b'Q' as usize;
pub const VK_R: usize = b'R' as usize;
pub const VK_S: usize = b'S' as usize;
pub const VK_T: usize = b'T' as usize;
pub const VK_V: usize = b'V' as usize;
pub const VK_W: usize = b'W' as usize;
pub const VK_X: usize = b'X' as usize;
pub const VK_Z: usize = b'Z' as usize;
pub const VK_F11: usize = 0x7A;
pub const VK_F12: usize = 0x7B;

pub type HWND = isize;
pub type HDC = isize;
pub type HGLRC = isize;
pub type HINSTANCE = isize;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type WndProc = extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: u32,
    pub style: u32,
    pub lpfnWndProc: WndProc,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: isize,
    pub hCursor: isize,
    pub hbrBackground: isize,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: isize,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: u32,
    pub pt: POINT,
}

#[repr(C)]
pub struct PIXELFORMATDESCRIPTOR {
    pub nSize: u16,
    pub nVersion: u16,
    pub dwFlags: u32,
    pub iPixelType: u8,
    pub cColorBits: u8,
    pub cRedBits: u8,
    pub cRedShift: u8,
    pub cGreenBits: u8,
    pub cGreenShift: u8,
    pub cBlueBits: u8,
    pub cBlueShift: u8,
    pub cAlphaBits: u8,
    pub cAlphaShift: u8,
    pub cAccumBits: u8,
    pub cAccumRedBits: u8,
    pub cAccumGreenBits: u8,
    pub cAccumBlueBits: u8,
    pub cAccumAlphaBits: u8,
    pub cDepthBits: u8,
    pub cStencilBits: u8,
    pub cAuxBuffers: u8,
    pub iLayerType: u8,
    pub bReserved: u8,
    pub dwLayerMask: u32,
    pub dwVisibleMask: u32,
    pub dwDamageMask: u32,
}

#[repr(C)]
pub struct RAWINPUTDEVICE {
    pub usUsagePage: u16,
    pub usUsage: u16,
    pub dwFlags: u32,
    pub hwndTarget: HWND,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct RAWINPUTHEADER {
    pub dwType: u32,
    pub dwSize: u32,
    pub hDevice: isize,
    pub wParam: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct RAWMOUSE {
    pub usFlags: u16,
    pub ulButtons: u32,
    pub ulRawButtons: u32,
    pub lLastX: i32,
    pub lLastY: i32,
    pub ulExtraInformation: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct RAWINPUT {
    pub header: RAWINPUTHEADER,
    pub mouse: RAWMOUSE,
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    pub fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    fn GetLastError() -> u32;
    fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> isize;
    fn GlobalLock(hMem: isize) -> *mut std::ffi::c_void;
    fn GlobalUnlock(hMem: isize) -> i32;
    fn GlobalFree(hMem: isize) -> isize;
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        dwExStyle: u32,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: u32,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: isize,
        hInstance: HINSTANCE,
        lpParam: *mut std::ffi::c_void,
    ) -> HWND;
    fn DestroyWindow(hWnd: HWND) -> i32;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> i32;
    fn DefWindowProcW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn PeekMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: u32, wMsgFilterMax: u32, wRemoveMsg: u32) -> i32;
    fn TranslateMessage(lpMsg: *const MSG) -> i32;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> isize;
    fn AdjustWindowRect(lpRect: *mut RECT, dwStyle: u32, bMenu: i32) -> i32;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> i32;
    fn ClientToScreen(hWnd: HWND, lpPoint: *mut POINT) -> i32;
    fn ClipCursor(lpRect: *const RECT) -> i32;
    fn ShowCursor(bShow: i32) -> i32;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn RegisterRawInputDevices(pRawInputDevices: *const RAWINPUTDEVICE, uiNumDevices: u32, cbSize: u32) -> i32;
    fn GetRawInputData(
        hRawInput: isize,
        uiCommand: u32,
        pData: *mut std::ffi::c_void,
        pcbSize: *mut u32,
        cbSizeHeader: u32,
    ) -> u32;
    fn SetForegroundWindow(hWnd: HWND) -> i32;
    fn SetFocus(hWnd: HWND) -> HWND;
    fn ValidateRect(hWnd: HWND, lpRect: *const RECT) -> i32;
    fn UpdateWindow(hWnd: HWND) -> i32;
    fn OpenClipboard(hWndNewOwner: HWND) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(uFormat: u32, hMem: isize) -> isize;
    fn GetClipboardData(uFormat: u32) -> isize;
    fn CloseClipboard() -> i32;
}

#[repr(C)]
struct BITMAPINFOHEADER {
    biSize: u32,
    biWidth: i32,
    biHeight: i32,
    biPlanes: u16,
    biBitCount: u16,
    biCompression: u32,
    biSizeImage: u32,
    biXPelsPerMeter: i32,
    biYPelsPerMeter: i32,
    biClrUsed: u32,
    biClrImportant: u32,
}

#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    fn ChoosePixelFormat(hdc: HDC, ppfd: *const PIXELFORMATDESCRIPTOR) -> i32;
    fn DescribePixelFormat(hdc: HDC, iPixelFormat: i32, nBytes: u32, ppfd: *mut PIXELFORMATDESCRIPTOR) -> i32;
    fn SetPixelFormat(hdc: HDC, format: i32, ppfd: *const PIXELFORMATDESCRIPTOR) -> i32;
    fn SwapBuffers(hdc: HDC) -> i32;
    fn SetDIBitsToDevice(
        hdc: HDC,
        xDest: i32,
        yDest: i32,
        w: u32,
        h: u32,
        xSrc: i32,
        ySrc: i32,
        startScan: u32,
        cLines: u32,
        lpvBits: *const std::ffi::c_void,
        lpbmi: *const BITMAPINFOHEADER,
        colorUse: u32,
    ) -> i32;
}

#[link(name = "opengl32", kind = "raw-dylib")]
extern "system" {
    fn wglCreateContext(hdc: HDC) -> HGLRC;
    fn wglDeleteContext(hglrc: HGLRC) -> i32;
    fn wglMakeCurrent(hdc: HDC, hglrc: HGLRC) -> i32;
    pub fn wglGetProcAddress(lpszProc: *const i8) -> *mut std::ffi::c_void;
}

#[link(name = "winmm", kind = "raw-dylib")]
extern "system" {
    fn timeBeginPeriod(uPeriod: u32) -> u32;
    fn timeEndPeriod(uPeriod: u32) -> u32;
}

/// Enables or disables 1ms Windows scheduler timer resolution for accurate QPC + `thread::sleep` FPS capping.
pub fn set_high_res_timer(enable: bool) {
    unsafe {
        if enable {
            timeBeginPeriod(1);
        } else {
            timeEndPeriod(1);
        }
    }
}

/// Copies UTF-8 text to the Windows clipboard (zero external crates).
pub fn clipboard_set_text(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    unsafe {
        if OpenClipboard(*addr_of_mut!(MAIN_HWND)) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem == 0 {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            GlobalFree(hmem);
            CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(hmem);
        let ok = SetClipboardData(CF_UNICODETEXT, hmem) != 0;
        if !ok {
            GlobalFree(hmem);
        }
        CloseClipboard();
        ok
    }
}

/// Reads UTF-16 text from the Windows clipboard (zero external crates).
pub fn clipboard_get_text() -> Option<String> {
    unsafe {
        if OpenClipboard(*addr_of_mut!(MAIN_HWND)) == 0 {
            return None;
        }
        let hmem = GetClipboardData(CF_UNICODETEXT);
        if hmem == 0 {
            CloseClipboard();
            return None;
        }
        let ptr = GlobalLock(hmem) as *const u16;
        if ptr.is_null() {
            CloseClipboard();
            return None;
        }
        let mut len = 0usize;
        while len < 512 && *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        let s = String::from_utf16_lossy(slice);
        GlobalUnlock(hmem);
        CloseClipboard();
        Some(s)
    }
}

#[derive(Copy, Clone, Default)]
pub struct InputState {
    pub keys_down: [u64; 4],
    pub keys_pressed: [u64; 4],
    pub chars: [u8; 16],
    pub char_count: usize,
    pub mouse_dx: i32,
    pub mouse_dy: i32,
    pub mouse_buttons: u8,
    pub mouse_pressed: u8,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub focused: bool,
    pub resized: Option<(u32, u32)>,
    pub quit: bool,
}

impl InputState {
    #[inline]
    pub fn key_down(&self, vk: usize) -> bool {
        if vk >= 256 { return false; }
        (self.keys_down[vk / 64] & (1u64 << (vk % 64))) != 0
    }
    #[inline]
    pub fn key_pressed(&self, vk: usize) -> bool {
        if vk >= 256 { return false; }
        (self.keys_pressed[vk / 64] & (1u64 << (vk % 64))) != 0
    }
    #[inline]
    pub fn mouse_down(&self, btn: u8) -> bool {
        (self.mouse_buttons & (1 << btn)) != 0
    }
    #[inline]
    pub fn mouse_hit(&self, btn: u8) -> bool {
        (self.mouse_pressed & (1 << btn)) != 0
    }
    #[inline]
    pub fn typed_chars(&self) -> &[u8] {
        &self.chars[..self.char_count.min(self.chars.len())]
    }
    pub fn clear_edge_triggers(&mut self) {
        self.keys_pressed = [0; 4];
        self.char_count = 0;
        self.mouse_pressed = 0;
        self.mouse_dx = 0;
        self.mouse_dy = 0;
    }
    fn set_key(&mut self, vk: usize, down: bool) {
        if vk >= 256 { return; }
        let mask = 1u64 << (vk % 64);
        let word = vk / 64;
        let was = (self.keys_down[word] & mask) != 0;
        if down {
            self.keys_down[word] |= mask;
            if !was {
                self.keys_pressed[word] |= mask;
            }
        } else {
            self.keys_down[word] &= !mask;
        }
    }
    fn push_char(&mut self, ch: u8) {
        if self.char_count < self.chars.len() {
            self.chars[self.char_count] = ch;
            self.char_count += 1;
        }
    }
}

static mut MAIN_HWND: HWND = 0;

static mut GLOBAL_INPUT: InputState = InputState {
    keys_down: [0; 4],
    keys_pressed: [0; 4],
    chars: [0; 16],
    char_count: 0,
    mouse_dx: 0,
    mouse_dy: 0,
    mouse_buttons: 0,
    mouse_pressed: 0,
    mouse_x: 0,
    mouse_y: 0,
    focused: true,
    resized: None,
    quit: false,
};

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_CLOSE | WM_DESTROY => {
                if hwnd == *addr_of_mut!(MAIN_HWND) && hwnd != 0 {
                    (*addr_of_mut!(GLOBAL_INPUT)).quit = true;
                    PostQuitMessage(0);
                }
                0
            }
            WM_SIZE => {
                let w = (lparam & 0xFFFF) as u32;
                let h = ((lparam >> 16) & 0xFFFF) as u32;
                if w > 0 && h > 0 {
                    (*addr_of_mut!(GLOBAL_INPUT)).resized = Some((w, h));
                }
                0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                ValidateRect(hwnd, null());
                0
            }
            WM_SETFOCUS => {
                (*addr_of_mut!(GLOBAL_INPUT)).focused = true;
                0
            }
            WM_KILLFOCUS => {
                let g = addr_of_mut!(GLOBAL_INPUT);
                (*g).focused = false;
                (*g).keys_down = [0; 4];
                (*g).mouse_buttons = 0;
                ClipCursor(null());
                while ShowCursor(1) < 0 {}
                0
            }
            WM_KEYDOWN => {
                (*addr_of_mut!(GLOBAL_INPUT)).set_key(wparam & 0xFF, true);
                0
            }
            WM_KEYUP => {
                (*addr_of_mut!(GLOBAL_INPUT)).set_key(wparam & 0xFF, false);
                0
            }
            WM_CHAR => {
                if (32..=126).contains(&wparam) {
                    (*addr_of_mut!(GLOBAL_INPUT)).push_char(wparam as u8);
                }
                0
            }
            WM_SYSKEYDOWN | WM_SYSKEYUP => {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_LBUTTONDOWN => {
                let g = addr_of_mut!(GLOBAL_INPUT);
                (*g).mouse_buttons |= 1;
                (*g).mouse_pressed |= 1;
                0
            }
            WM_LBUTTONUP => {
                (*addr_of_mut!(GLOBAL_INPUT)).mouse_buttons &= !1;
                0
            }
            WM_RBUTTONDOWN => {
                let g = addr_of_mut!(GLOBAL_INPUT);
                (*g).mouse_buttons |= 2;
                (*g).mouse_pressed |= 2;
                0
            }
            WM_RBUTTONUP => {
                (*addr_of_mut!(GLOBAL_INPUT)).mouse_buttons &= !2;
                0
            }
            WM_MBUTTONDOWN => {
                let g = addr_of_mut!(GLOBAL_INPUT);
                (*g).mouse_buttons |= 4;
                (*g).mouse_pressed |= 4;
                0
            }
            WM_MBUTTONUP => {
                (*addr_of_mut!(GLOBAL_INPUT)).mouse_buttons &= !4;
                0
            }
            WM_MOUSEMOVE => {
                let g = addr_of_mut!(GLOBAL_INPUT);
                (*g).mouse_x = (lparam & 0xFFFF) as i16 as i32;
                (*g).mouse_y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                0
            }
            WM_INPUT => {
                let hdr_sz = std::mem::size_of::<RAWINPUTHEADER>() as u32;
                let mut size = std::mem::size_of::<RAWINPUT>() as u32;
                let mut raw: RAWINPUT = std::mem::zeroed();
                let res = GetRawInputData(
                    lparam,
                    RID_INPUT,
                    &mut raw as *mut _ as *mut _,
                    &mut size,
                    hdr_sz,
                );
                if res != u32::MAX && res >= hdr_sz && raw.header.dwType == RIM_TYPEMOUSE {
                    if (raw.mouse.usFlags & 0x01) == 0 {
                        let g = addr_of_mut!(GLOBAL_INPUT);
                        (*g).mouse_dx += raw.mouse.lLastX;
                        (*g).mouse_dy += raw.mouse.lLastY;
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct Window {
    pub hwnd: HWND,
    pub hdc: HDC,
    pub hglrc: HGLRC,
    width: u32,
    height: u32,
    cursor_locked: bool,
    swap_interval: Option<extern "system" fn(i32) -> i32>,
    _not_send_sync: PhantomData<*const ()>,
}

fn valid_wgl_proc(p: *mut std::ffi::c_void) -> bool {
    let v = p as isize;
    !p.is_null() && v != 1 && v != 2 && v != 3 && v != -1
}

impl Window {
    pub fn create(title: &str, width: u32, height: u32, show: bool) -> Result<Self, &'static str> {
        unsafe {
            let hinst = GetModuleHandleW(null());
            let class_name = to_wide("SlabbreakerWinClass");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_OWNDC | CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: wnd_proc,
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: 0,
                hCursor: LoadCursorW(0, 32512 as *const u16),
                hbrBackground: 0,
                lpszMenuName: null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: 0,
            };
            RegisterClassExW(&wc);

            let dummy_hwnd = CreateWindowExW(
                0,
                to_wide("STATIC").as_ptr(),
                to_wide("dummy").as_ptr(),
                WS_OVERLAPPEDWINDOW,
                0, 0, 64, 64, 0, 0, hinst, null_mut(),
            );
            if dummy_hwnd == 0 {
                return Err("CreateWindowExW dummy failed");
            }
            let dummy_dc = GetDC(dummy_hwnd);
            let pfd = make_pfd();
            let pf = ChoosePixelFormat(dummy_dc, &pfd);
            if pf == 0 || SetPixelFormat(dummy_dc, pf, &pfd) == 0 {
                DestroyWindow(dummy_hwnd);
                return Err("Dummy SetPixelFormat failed");
            }
            let dummy_rc = wglCreateContext(dummy_dc);
            if dummy_rc == 0 || wglMakeCurrent(dummy_dc, dummy_rc) == 0 {
                DestroyWindow(dummy_hwnd);
                return Err("Dummy wglCreateContext failed");
            }

            type WglCreateContextAttribsARB = extern "system" fn(HDC, HGLRC, *const i32) -> HGLRC;
            type WglChoosePixelFormatARB = extern "system" fn(HDC, *const i32, *const f32, u32, *mut i32, *mut u32) -> i32;
            type WglSwapIntervalEXT = extern "system" fn(i32) -> i32;
            let name_attribs = CString::new("wglCreateContextAttribsARB").unwrap();
            let name_choose_pf = CString::new("wglChoosePixelFormatARB").unwrap();
            let name_swap = CString::new("wglSwapIntervalEXT").unwrap();
            let p_attribs = wglGetProcAddress(name_attribs.as_ptr());
            let p_choose_pf = wglGetProcAddress(name_choose_pf.as_ptr());
            let p_swap = wglGetProcAddress(name_swap.as_ptr());
            let create_attribs: Option<WglCreateContextAttribsARB> = if valid_wgl_proc(p_attribs) {
                Some(std::mem::transmute(p_attribs))
            } else {
                None
            };
            let choose_pf_arb: Option<WglChoosePixelFormatARB> = if valid_wgl_proc(p_choose_pf) {
                Some(std::mem::transmute(p_choose_pf))
            } else {
                None
            };
            let swap_interval: Option<WglSwapIntervalEXT> = if valid_wgl_proc(p_swap) {
                Some(std::mem::transmute(p_swap))
            } else {
                None
            };

            wglMakeCurrent(0, 0);
            wglDeleteContext(dummy_rc);
            ReleaseDC(dummy_hwnd, dummy_dc);
            DestroyWindow(dummy_hwnd);

            let mut rect = RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 };
            AdjustWindowRect(&mut rect, WS_OVERLAPPEDWINDOW, 0);
            let win_w = rect.right - rect.left;
            let win_h = rect.bottom - rect.top;
            let scr_w = GetSystemMetrics(0);
            let scr_h = GetSystemMetrics(1);
            let pos_x = ((scr_w - win_w) / 2).max(0);
            let pos_y = ((scr_h - win_h) / 2).max(0);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                to_wide(title).as_ptr(),
                WS_OVERLAPPEDWINDOW,
                pos_x, pos_y, win_w, win_h, 0, 0, hinst, null_mut(),
            );
            if hwnd == 0 {
                return Err("CreateWindowExW failed");
            }
            *addr_of_mut!(MAIN_HWND) = hwnd;
            let g = addr_of_mut!(GLOBAL_INPUT);
            (*g).quit = false;
            (*g).focused = true;
            (*g).keys_down = [0; 4];
            (*g).keys_pressed = [0; 4];
            (*g).char_count = 0;
            (*g).mouse_buttons = 0;
            (*g).mouse_pressed = 0;

            let hdc = GetDC(hwnd);
            let mut pf2 = 0i32;
            let mut pfd2 = make_pfd();
            if let Some(choose) = choose_pf_arb {
                let pi_attribs = [
                    WGL_DRAW_TO_WINDOW_ARB, 1,
                    WGL_SUPPORT_OPENGL_ARB, 1,
                    WGL_DOUBLE_BUFFER_ARB, 1,
                    WGL_SWAP_METHOD_ARB, WGL_SWAP_COPY_ARB,
                    WGL_ACCELERATION_ARB, WGL_FULL_ACCELERATION_ARB,
                    WGL_PIXEL_TYPE_ARB, WGL_TYPE_RGBA_ARB,
                    WGL_COLOR_BITS_ARB, 32,
                    WGL_ALPHA_BITS_ARB, 8,
                    WGL_DEPTH_BITS_ARB, 24,
                    WGL_STENCIL_BITS_ARB, 8,
                    0,
                ];
                let mut num_fmts = 0u32;
                if choose(hdc, pi_attribs.as_ptr(), null(), 1, &mut pf2, &mut num_fmts) != 0 && num_fmts > 0 && pf2 != 0 {
                    DescribePixelFormat(hdc, pf2, std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u32, &mut pfd2);
                } else {
                    pf2 = 0;
                }
            }
            if pf2 == 0 {
                pf2 = ChoosePixelFormat(hdc, &pfd2);
            }
            if pf2 == 0 || SetPixelFormat(hdc, pf2, &pfd2) == 0 {
                DestroyWindow(hwnd);
                return Err("SetPixelFormat failed");
            }

            let mut hglrc = 0;
            if let Some(f) = create_attribs {
                for &(maj, min, prof) in &[(3, 3, WGL_CONTEXT_CORE_PROFILE_BIT_ARB), (3, 2, WGL_CONTEXT_CORE_PROFILE_BIT_ARB), (3, 1, 0), (3, 0, 0)] {
                    let attribs = if prof != 0 {
                        [WGL_CONTEXT_MAJOR_VERSION_ARB, maj, WGL_CONTEXT_MINOR_VERSION_ARB, min, WGL_CONTEXT_PROFILE_MASK_ARB, prof, 0]
                    } else {
                        [WGL_CONTEXT_MAJOR_VERSION_ARB, maj, WGL_CONTEXT_MINOR_VERSION_ARB, min, 0, 0, 0]
                    };
                    hglrc = f(hdc, 0, attribs.as_ptr());
                    if hglrc != 0 {
                        break;
                    }
                }
            }
            if hglrc == 0 {
                hglrc = wglCreateContext(hdc);
            }
            if hglrc == 0 || wglMakeCurrent(hdc, hglrc) == 0 {
                DestroyWindow(hwnd);
                return Err("OpenGL 3.3 context creation failed");
            }

            if let Some(si) = swap_interval {
                si(0);
            }

            let rid = RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x02,
                dwFlags: 0,
                hwndTarget: hwnd,
            };
            RegisterRawInputDevices(&rid, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32);

            if show {
                ShowWindow(hwnd, SW_SHOW);
                UpdateWindow(hwnd);
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }

            Ok(Self {
                hwnd,
                hdc,
                hglrc,
                width,
                height,
                cursor_locked: false,
                swap_interval,
                _not_send_sync: PhantomData,
            })
        }
    }

    pub fn poll_events(&mut self, input: &mut InputState) -> bool {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    GLOBAL_INPUT.quit = true;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let g = addr_of_mut!(GLOBAL_INPUT);
            input.keys_down = (*g).keys_down;
            input.keys_pressed = (*g).keys_pressed;
            input.chars = (*g).chars;
            input.char_count = (*g).char_count;
            input.mouse_dx = (*g).mouse_dx;
            input.mouse_dy = (*g).mouse_dy;
            input.mouse_buttons = (*g).mouse_buttons;
            input.mouse_pressed = (*g).mouse_pressed;
            input.mouse_x = (*g).mouse_x;
            input.mouse_y = (*g).mouse_y;
            input.focused = (*g).focused;
            input.resized = (*g).resized.take();
            input.quit = (*g).quit;

            (*g).keys_pressed = [0; 4];
            (*g).char_count = 0;
            (*g).mouse_pressed = 0;
            (*g).mouse_dx = 0;
            (*g).mouse_dy = 0;

            if let Some((w, h)) = input.resized {
                self.width = w;
                self.height = h;
            }
            if self.cursor_locked && input.focused {
                self.clip_cursor_to_center();
            }
            !input.quit
        }
    }

    pub fn set_cursor_locked(&mut self, locked: bool) {
        if self.cursor_locked == locked {
            return;
        }
        self.cursor_locked = locked;
        unsafe {
            if locked {
                while ShowCursor(0) >= 0 {}
                self.clip_cursor_to_center();
            } else {
                ClipCursor(null());
                while ShowCursor(1) < 0 {}
            }
        }
    }

    unsafe fn clip_cursor_to_center(&self) {
        let mut r = RECT::default();
        GetClientRect(self.hwnd, &mut r);
        if r.right <= 8 || r.bottom <= 8 {
            return;
        }
        let mut tl = POINT { x: (r.right / 2) - 4, y: (r.bottom / 2) - 4 };
        let mut br = POINT { x: (r.right / 2) + 4, y: (r.bottom / 2) + 4 };
        ClientToScreen(self.hwnd, &mut tl);
        ClientToScreen(self.hwnd, &mut br);
        let clip = RECT { left: tl.x, top: tl.y, right: br.x, bottom: br.y };
        ClipCursor(&clip);
    }

    pub fn set_vsync(&self, enabled: bool) {
        if let Some(si) = self.swap_interval {
            si(if enabled { 1 } else { 0 });
        }
    }

    pub fn swap_buffers(&self) {
        unsafe {
            SwapBuffers(self.hdc);
        }
    }

    /// Presents raw BGRA pixel data directly from a pointer (zero-copy from mapped PBO or slice).
    pub unsafe fn present_bgra_ptr(&self, w: u32, h: u32, ptr: *const std::ffi::c_void) {
        if w == 0 || h == 0 || ptr.is_null() {
            return;
        }
        let bmi = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: h as i32,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            biSizeImage: (w * h * 4) as u32,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        SetDIBitsToDevice(self.hdc, 0, 0, w, h, 0, 0, 0, h, ptr, &bmi, 0);
    }

    pub fn present_bgra(&self, w: u32, h: u32, bgra: &[u8]) {
        if w == 0 || h == 0 || bgra.len() < (w as usize * h as usize * 4) {
            return;
        }
        let bmi = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: h as i32,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            biSizeImage: (w * h * 4) as u32,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        unsafe {
            SetDIBitsToDevice(
                self.hdc,
                0,
                0,
                w,
                h,
                0,
                0,
                0,
                h,
                bgra.as_ptr() as *const std::ffi::c_void,
                &bmi,
                0,
            );
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.set_cursor_locked(false);
        unsafe {
            wglMakeCurrent(0, 0);
            if self.hglrc != 0 {
                wglDeleteContext(self.hglrc);
            }
            if self.hdc != 0 && self.hwnd != 0 {
                ReleaseDC(self.hwnd, self.hdc);
            }
            if self.hwnd != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

fn make_pfd() -> PIXELFORMATDESCRIPTOR {
    PIXELFORMATDESCRIPTOR {
        nSize: std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16,
        nVersion: 1,
        dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER | PFD_SWAP_COPY,
        iPixelType: PFD_TYPE_RGBA,
        cColorBits: 32,
        cRedBits: 0,
        cRedShift: 0,
        cGreenBits: 0,
        cGreenShift: 0,
        cBlueBits: 0,
        cBlueShift: 0,
        cAlphaBits: 8,
        cAlphaShift: 0,
        cAccumBits: 0,
        cAccumRedBits: 0,
        cAccumGreenBits: 0,
        cAccumBlueBits: 0,
        cAccumAlphaBits: 0,
        cDepthBits: 24,
        cStencilBits: 8,
        cAuxBuffers: 0,
        iLayerType: PFD_MAIN_PLANE,
        bReserved: 0,
        dwLayerMask: 0,
        dwVisibleMask: 0,
        dwDamageMask: 0,
    }
}
