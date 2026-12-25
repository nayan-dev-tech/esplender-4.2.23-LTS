// Universal Windows hardware detector (CPU, SIMD, RAM, GPU, optimal backend & tuning).
// Zero external crates, zero hardcoded user paths — works on any Windows 10/11 PC.

use std::os::windows::process::CommandExt;
use std::process::Command;

use crate::win32_gl::{probe_native_opengl, NativeGlInfo};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Native,
    D3d12Warp,
    LlvmPipe,
}

impl Backend {
    pub fn as_str(&self) -> &'static str {
        match self {
            Backend::Native => "native",
            Backend::D3d12Warp => "d3d12",
            Backend::LlvmPipe => "llvmpipe",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Backend::Native => "Native GPU OpenGL 4.3+",
            Backend::D3d12Warp => "Mesa3D D3D12 WARP (OpenGL 4.6)",
            Backend::LlvmPipe => "Mesa3D llvmpipe (OpenGL 4.6 AVX)",
        }
    }

    pub fn is_software(&self) -> bool {
        !matches!(self, Backend::Native)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Ultra,
    Balanced,
    Quality,
}

impl Profile {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ultra" | "fast" | "fps" => Some(Profile::Ultra),
            "balanced" | "default" | "normal" => Some(Profile::Balanced),
            "quality" | "high" => Some(Profile::Quality),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Profile::Ultra => "ultra",
            Profile::Balanced => "balanced",
            Profile::Quality => "quality",
        }
    }
}

#[derive(Debug, Clone)]
pub struct HardwareReport {
    pub cpu_brand: String,
    pub logical_threads: usize,
    pub has_avx: bool,
    pub has_avx2: bool,
    pub has_f16c: bool,
    pub total_ram_mb: u64,
    pub avail_ram_mb: u64,
    pub gpu_name: String,
    pub gpu_driver: String,
    pub native_gl: NativeGlInfo,
    pub recommended_backend: Backend,
    pub recommended_threads: usize,
    pub recommended_cache_mb: u64,
    pub recommended_undo_mb: u64,
    pub recommended_undo_steps: u32,
}

#[repr(C)]
struct MemoryStatusEx {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalMemoryStatusEx(buf: *mut MemoryStatusEx) -> i32;
}

pub fn query_ram_mb() -> (u64, u64) {
    let mut ms = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut ms) != 0 {
            return (ms.ull_total_phys / (1024 * 1024), ms.ull_avail_phys / (1024 * 1024));
        }
    }
    (8192, 4096)
}

#[cfg(target_arch = "x86_64")]
fn detect_simd() -> (bool, bool, bool) {
    let avx = is_x86_feature_detected!("avx");
    let avx2 = is_x86_feature_detected!("avx2");
    let f16c = is_x86_feature_detected!("f16c");
    (avx, avx2, f16c)
}

#[cfg(not(target_arch = "x86_64"))]
fn detect_simd() -> (bool, bool, bool) {
    (false, false, false)
}

fn reg_query_value(key: &str, value: &str) -> Option<String> {
    let out = Command::new("reg.exe")
        .args(["query", key, "/v", value])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if line.contains(value) {
            if let Some(pos) = line.find("REG_SZ") {
                return Some(line[pos + 6..].trim().to_string());
            }
        }
    }
    None
}

fn detect_cpu_brand() -> String {
    reg_query_value(
        r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_else(|| "Unknown CPU".to_string())
}

fn detect_gpu_registry() -> (String, String) {
    for i in 0..4 {
        let key = format!(
            r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\000{}",
            i
        );
        if let Some(desc) = reg_query_value(&key, "DriverDesc") {
            let ver = reg_query_value(&key, "DriverVersion").unwrap_or_default();
            return (desc, ver);
        }
    }
    ("Unknown GPU".to_string(), String::new())
}

pub fn compute_recommended_threads(logical_threads: usize) -> usize {
    // On 4C/8T and larger CPUs, staying near physical core count avoids Hyper-Threading
    // contention and leaves headroom for Blender UI, parallel shader compilation, and Windows DWM.
    if logical_threads <= 2 {
        logical_threads.max(1)
    } else if logical_threads <= 4 {
        logical_threads - 1
    } else {
        (logical_threads / 2).clamp(3, 12)
    }
}

pub fn compute_memory_budgets(total_ram_mb: u64, profile: Profile) -> (u64, u64, u32) {
    // Returns (memory_cache_limit_mb, undo_memory_limit_mb, undo_steps)
    let (cache_pct, undo_pct, steps) = match profile {
        Profile::Ultra => (8, 4, 24),
        Profile::Balanced => (12, 6, 32),
        Profile::Quality => (20, 10, 48),
    };
    let cache = (total_ram_mb * cache_pct / 100).clamp(512, 4096);
    let undo = (total_ram_mb * undo_pct / 100).clamp(256, 2048);
    (cache, undo, steps)
}

pub fn detect_hardware() -> HardwareReport {
    let cpu_brand = detect_cpu_brand();
    let logical_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let (has_avx, has_avx2, has_f16c) = detect_simd();
    let (total_ram_mb, avail_ram_mb) = query_ram_mb();
    let (gpu_name, gpu_driver) = detect_gpu_registry();
    let native_gl = probe_native_opengl();

    let recommended_backend = if native_gl.blender42_native_ready {
        Backend::Native
    } else {
        // Benchmarked winner for interactive 3D Viewport FPS on legacy GPUs (24.42 FPS vs 11.78 FPS on i7-3770).
        // Users doing heavy EEVEE Next batch renders can pass `--backend d3d12` for faster DXIL compilation.
        Backend::LlvmPipe
    };

    let recommended_threads = compute_recommended_threads(logical_threads);
    let (recommended_cache_mb, recommended_undo_mb, recommended_undo_steps) =
        compute_memory_budgets(total_ram_mb, Profile::Balanced);

    HardwareReport {
        cpu_brand,
        logical_threads,
        has_avx,
        has_avx2,
        has_f16c,
        total_ram_mb,
        avail_ram_mb,
        gpu_name,
        gpu_driver,
        native_gl,
        recommended_backend,
        recommended_threads,
        recommended_cache_mb,
        recommended_undo_mb,
        recommended_undo_steps,
    }
}

pub fn print_report(hw: &HardwareReport) {
    println!("=============================================================");
    println!("  esplender 4.2.23 LTS — Hardware & OpenGL Compatibility");
    println!("=============================================================");
    println!(
        "  CPU              : {} ({} threads | AVX={} AVX2={} F16C={})",
        hw.cpu_brand, hw.logical_threads, hw.has_avx, hw.has_avx2, hw.has_f16c
    );
    println!(
        "  RAM              : {} MB total | {} MB free",
        hw.total_ram_mb, hw.avail_ram_mb
    );
    println!(
        "  GPU (Registry)   : {} (driver {})",
        hw.gpu_name, hw.gpu_driver
    );
    println!(
        "  Native OpenGL    : {} [{} / {}] (core {}.{}, ok={}, SSBO bindings: {})",
        hw.native_gl.version,
        hw.native_gl.vendor,
        hw.native_gl.renderer,
        hw.native_gl.major,
        hw.native_gl.minor,
        hw.native_gl.ok,
        hw.native_gl.max_ssbo_bindings
    );
    println!(
        "  Native GL4.3+ OK : {} (Blender 4.2 EEVEE Next needs >8 SSBOs)",
        if hw.native_gl.blender42_native_ready { "YES" } else { "NO (will use Mesa3D)" }
    );
    println!("  Best Backend     : {}", hw.recommended_backend.display_name());
    println!("  Tuned Threads    : {} (keeps headroom for Windows UI)", hw.recommended_threads);
    println!(
        "  Memory Budgets   : Cache {} MB | Undo {} MB ({} steps)",
        hw.recommended_cache_mb, hw.recommended_undo_mb, hw.recommended_undo_steps
    );
    println!("=============================================================");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_tuning_scales_cleanly() {
        assert_eq!(compute_recommended_threads(1), 1);
        assert_eq!(compute_recommended_threads(2), 2);
        assert_eq!(compute_recommended_threads(4), 3);
        assert_eq!(compute_recommended_threads(8), 4);
        assert_eq!(compute_recommended_threads(16), 8);
        assert_eq!(compute_recommended_threads(32), 12);
    }

    #[test]
    fn memory_budgets_stay_safe() {
        let (c, u, s) = compute_memory_budgets(8192, Profile::Balanced);
        assert_eq!(c, 983);
        assert_eq!(u, 491);
        assert_eq!(s, 32);

        let (cu, uu, _) = compute_memory_budgets(4096, Profile::Ultra);
        assert!(cu >= 512);
        assert!(uu >= 256);
    }

    #[test]
    fn profile_parser_works() {
        assert_eq!(Profile::from_str("ultra"), Some(Profile::Ultra));
        assert_eq!(Profile::from_str("BALANCED"), Some(Profile::Balanced));
        assert_eq!(Profile::from_str("quality"), Some(Profile::Quality));
        assert_eq!(Profile::from_str("bogus"), None);
    }
}
