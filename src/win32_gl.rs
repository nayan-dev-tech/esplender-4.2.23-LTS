// Direct Win32 OpenGL probe — checks the REAL system GPU OpenGL driver
// (strictly loads System32\opengl32.dll so local wrapper DLLs never mask hardware).

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_uint, c_void};
use std::ptr;

#[derive(Debug, Clone)]
pub struct NativeGlInfo {
    pub ok: bool,
    pub vendor: String,
    pub renderer: String,
    pub version: String,
    pub major: i32,
    pub minor: i32,
    pub max_ssbo_bindings: i32,
    pub blender42_native_ready: bool,
}

impl NativeGlInfo {
    pub fn unavailable() -> Self {
        Self {
            ok: false,
            vendor: "Unknown".into(),
            renderer: "Unknown".into(),
            version: "Unavailable".into(),
            major: 0,
            minor: 0,
            max_ssbo_bindings: 0,
            blender42_native_ready: false,
        }
    }
}

const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
const CS_OWNDC: u32 = 0x0020;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const PFD_TYPE_RGBA: u8 = 0;
const PFD_DOUBLEBUFFER: u32 = 0x0000_0001;
const PFD_DRAW_TO_WINDOW: u32 = 0x0000_0004;
const PFD_SUPPORT_OPENGL: u32 = 0x0000_0020;

const GL_VENDOR: c_uint = 0x1F00;
const GL_RENDERER: c_uint = 0x1F01;
const GL_VERSION: c_uint = 0x1F02;
const GL_MAJOR_VERSION: c_uint = 0x821B;
const GL_MINOR_VERSION: c_uint = 0x821C;
const GL_MAX_SHADER_STORAGE_BUFFER_BINDINGS: c_uint = 0x90DD;

const WGL_CONTEXT_MAJOR_VERSION_ARB: c_int = 0x2091;
const WGL_CONTEXT_MINOR_VERSION_ARB: c_int = 0x2092;
const WGL_CONTEXT_PROFILE_MASK_ARB: c_int = 0x9126;
const WGL_CONTEXT_CORE_PROFILE_BIT_ARB: c_int = 0x0000_0001;

#[repr(C)]
struct WndClassA {
    style: c_uint,
    lpfn_wnd_proc: unsafe extern "system" fn(*mut c_void, c_uint, usize, isize) -> isize,
    cb_cls_extra: c_int,
    cb_wnd_extra: c_int,
    h_instance: *mut c_void,
    h_icon: *mut c_void,
    h_cursor: *mut c_void,
    hbr_background: *mut c_void,
    lpsz_menu_name: *const c_char,
    lpsz_class_name: *const c_char,
}

#[repr(C)]
struct PixelFormatDescriptor {
    n_size: u16,
    n_version: u16,
    dw_flags: u32,
    i_pixel_type: u8,
    c_color_bits: u8,
    c_red_bits: u8,
    c_red_shift: u8,
    c_green_bits: u8,
    c_green_shift: u8,
    c_blue_bits: u8,
    c_blue_shift: u8,
    c_alpha_bits: u8,
    c_alpha_shift: u8,
    c_accum_bits: u8,
    c_accum_red_bits: u8,
    c_accum_green_bits: u8,
    c_accum_blue_bits: u8,
    c_accum_alpha_bits: u8,
    c_depth_bits: u8,
    c_stencil_bits: u8,
    c_aux_buffers: u8,
    i_layer_type: u8,
    b_reserved: u8,
    dw_layer_mask: u32,
    dw_visible_mask: u32,
    dw_damage_mask: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
}

#[link(name = "user32")]
extern "system" {
    fn DefWindowProcA(hwnd: *mut c_void, msg: c_uint, w: usize, l: isize) -> isize;
    fn RegisterClassA(wc: *const WndClassA) -> u16;
    fn CreateWindowExA(
        ex_style: u32,
        class_name: *const c_char,
        window_name: *const c_char,
        style: u32,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        parent: *mut c_void,
        menu: *mut c_void,
        inst: *mut c_void,
        param: *mut c_void,
    ) -> *mut c_void;
    fn DestroyWindow(hwnd: *mut c_void) -> c_int;
    fn GetDC(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> c_int;
}

#[link(name = "gdi32")]
extern "system" {
    fn ChoosePixelFormat(hdc: *mut c_void, pfd: *const PixelFormatDescriptor) -> c_int;
    fn SetPixelFormat(hdc: *mut c_void, fmt: c_int, pfd: *const PixelFormatDescriptor) -> c_int;
}

type FnWglCreateContext = extern "system" fn(*mut c_void) -> *mut c_void;
type FnWglDeleteContext = extern "system" fn(*mut c_void) -> c_int;
type FnWglMakeCurrent = extern "system" fn(*mut c_void, *mut c_void) -> c_int;
type FnWglGetProcAddress = extern "system" fn(*const c_char) -> *mut c_void;
type FnWglCreateContextAttribsARB =
    extern "system" fn(*mut c_void, *mut c_void, *const c_int) -> *mut c_void;
type FnGlGetString = extern "system" fn(c_uint) -> *const u8;
type FnGlGetIntegerv = extern "system" fn(c_uint, *mut c_int);
type FnGlGetError = extern "system" fn() -> c_uint;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn proc_fn(h: *mut c_void, name: &str) -> *mut c_void {
    let c = CString::new(name).unwrap();
    GetProcAddress(h, c.as_ptr())
}

unsafe fn read_gl_str(gl_get_string: FnGlGetString, name: c_uint) -> String {
    let p = gl_get_string(name);
    if p.is_null() {
        return String::new();
    }
    CStr::from_ptr(p as *const c_char).to_string_lossy().into_owned()
}

pub fn probe_native_opengl() -> NativeGlInfo {
    unsafe {
        let gl_mod = LoadLibraryExW(to_wide("opengl32.dll").as_ptr(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if gl_mod.is_null() {
            return NativeGlInfo::unavailable();
        }

        let p_create = proc_fn(gl_mod, "wglCreateContext");
        let p_delete = proc_fn(gl_mod, "wglDeleteContext");
        let p_current = proc_fn(gl_mod, "wglMakeCurrent");
        let p_gpa = proc_fn(gl_mod, "wglGetProcAddress");
        let p_getstr = proc_fn(gl_mod, "glGetString");
        let p_getint = proc_fn(gl_mod, "glGetIntegerv");
        let p_geterr = proc_fn(gl_mod, "glGetError");
        if p_create.is_null() || p_delete.is_null() || p_current.is_null() || p_getstr.is_null() || p_getint.is_null() {
            return NativeGlInfo::unavailable();
        }

        let wgl_create: FnWglCreateContext = std::mem::transmute(p_create);
        let wgl_delete: FnWglDeleteContext = std::mem::transmute(p_delete);
        let wgl_current: FnWglMakeCurrent = std::mem::transmute(p_current);
        let wgl_gpa: FnWglGetProcAddress = std::mem::transmute(p_gpa);
        let gl_get_string: FnGlGetString = std::mem::transmute(p_getstr);
        let gl_get_int: FnGlGetIntegerv = std::mem::transmute(p_getint);
        let gl_get_error: FnGlGetError = std::mem::transmute(p_geterr);

        let cls_name = CString::new("EsplenderGlProbe").unwrap();
        let hinst = GetModuleHandleA(ptr::null());
        let wc = WndClassA {
            style: CS_OWNDC,
            lpfn_wnd_proc: DefWindowProcA,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: ptr::null_mut(),
            h_cursor: ptr::null_mut(),
            hbr_background: ptr::null_mut(),
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: cls_name.as_ptr(),
        };
        RegisterClassA(&wc);

        let hwnd = CreateWindowExA(
            0,
            cls_name.as_ptr(),
            cls_name.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            32,
            32,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );
        if hwnd.is_null() {
            return NativeGlInfo::unavailable();
        }

        let hdc = GetDC(hwnd);
        let pfd = PixelFormatDescriptor {
            n_size: std::mem::size_of::<PixelFormatDescriptor>() as u16,
            n_version: 1,
            dw_flags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
            i_pixel_type: PFD_TYPE_RGBA,
            c_color_bits: 32,
            c_red_bits: 0,
            c_red_shift: 0,
            c_green_bits: 0,
            c_green_shift: 0,
            c_blue_bits: 0,
            c_blue_shift: 0,
            c_alpha_bits: 0,
            c_alpha_shift: 0,
            c_accum_bits: 0,
            c_accum_red_bits: 0,
            c_accum_green_bits: 0,
            c_accum_blue_bits: 0,
            c_accum_alpha_bits: 0,
            c_depth_bits: 24,
            c_stencil_bits: 8,
            c_aux_buffers: 0,
            i_layer_type: 0,
            b_reserved: 0,
            dw_layer_mask: 0,
            dw_visible_mask: 0,
            dw_damage_mask: 0,
        };
        let pf = ChoosePixelFormat(hdc, &pfd);
        if pf == 0 || SetPixelFormat(hdc, pf, &pfd) == 0 {
            ReleaseDC(hwnd, hdc);
            DestroyWindow(hwnd);
            return NativeGlInfo::unavailable();
        }

        let mut rc = wgl_create(hdc);
        if rc.is_null() || wgl_current(hdc, rc) == 0 {
            if !rc.is_null() {
                wgl_delete(rc);
            }
            ReleaseDC(hwnd, hdc);
            DestroyWindow(hwnd);
            return NativeGlInfo::unavailable();
        }

        // Try creating highest Core Profile >= 4.3 if supported
        let p_cca = wgl_gpa(CString::new("wglCreateContextAttribsARB").unwrap().as_ptr());
        if !p_cca.is_null() {
            let cca: FnWglCreateContextAttribsARB = std::mem::transmute(p_cca);
            for (maj, min) in [(4, 6), (4, 5), (4, 4), (4, 3)] {
                let attribs = [
                    WGL_CONTEXT_MAJOR_VERSION_ARB,
                    maj,
                    WGL_CONTEXT_MINOR_VERSION_ARB,
                    min,
                    WGL_CONTEXT_PROFILE_MASK_ARB,
                    WGL_CONTEXT_CORE_PROFILE_BIT_ARB,
                    0,
                ];
                let core = cca(hdc, ptr::null_mut(), attribs.as_ptr());
                if !core.is_null() {
                    wgl_current(ptr::null_mut(), ptr::null_mut());
                    wgl_delete(rc);
                    rc = core;
                    wgl_current(hdc, rc);
                    break;
                }
            }
        }

        let vendor = read_gl_str(gl_get_string, GL_VENDOR);
        let renderer = read_gl_str(gl_get_string, GL_RENDERER);
        let version = read_gl_str(gl_get_string, GL_VERSION);

        let mut major = 0;
        let mut minor = 0;
        gl_get_int(GL_MAJOR_VERSION, &mut major);
        gl_get_int(GL_MINOR_VERSION, &mut minor);
        while gl_get_error() != 0 {}

        if major == 0 {
            let mut parts = version.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty());
            major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        }

        let mut max_ssbo = 0;
        gl_get_int(GL_MAX_SHADER_STORAGE_BUFFER_BINDINGS, &mut max_ssbo);
        if gl_get_error() != 0 {
            max_ssbo = 0;
        }

        // Blender 4.2 EEVEE Next requires OpenGL 4.3+ AND > 8 SSBO bindings.
        let blender42_native_ready = (major > 4 || (major == 4 && minor >= 3)) && max_ssbo > 8;

        wgl_current(ptr::null_mut(), ptr::null_mut());
        wgl_delete(rc);
        ReleaseDC(hwnd, hdc);
        DestroyWindow(hwnd);

        NativeGlInfo {
            ok: true,
            vendor,
            renderer,
            version,
            major,
            minor,
            max_ssbo_bindings: max_ssbo,
            blender42_native_ready,
        }
    }
}
