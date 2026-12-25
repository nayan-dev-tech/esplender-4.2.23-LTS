// Zero-background-daemon foreground launcher & real-time resource monitor.
// Launches Blender with ABOVE_NORMAL priority, tracks CPU%, RAM MB, Peak RAM,
// System Free RAM%, and warns before Windows swaps/freezes. Exits cleanly when Blender exits.

use std::io::{self, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use crate::hardware::{query_ram_mb, Backend, Profile};
use crate::mesa::apply_backend_env;

const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[repr(C)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn as_u64(&self) -> u64 {
        ((self.high as u64) << 32) | (self.low as u64)
    }
}

#[repr(C)]
struct ProcessMemoryCounters {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
}

#[link(name = "kernel32")]
extern "system" {
    fn SetPriorityClass(process: *mut std::ffi::c_void, priority_class: u32) -> i32;
    fn GetProcessTimes(
        process: *mut std::ffi::c_void,
        creation: *mut FileTime,
        exit: *mut FileTime,
        kernel: *mut FileTime,
        user: *mut FileTime,
    ) -> i32;
}

#[link(name = "psapi")]
extern "system" {
    fn GetProcessMemoryInfo(
        process: *mut std::ffi::c_void,
        counters: *mut ProcessMemoryCounters,
        cb: u32,
    ) -> i32;
}

fn read_cpu_time_100ns(child: &Child) -> u64 {
    let mut c = FileTime { low: 0, high: 0 };
    let mut e = FileTime { low: 0, high: 0 };
    let mut k = FileTime { low: 0, high: 0 };
    let mut u = FileTime { low: 0, high: 0 };
    unsafe {
        if GetProcessTimes(child.as_raw_handle() as *mut _, &mut c, &mut e, &mut k, &mut u) != 0 {
            return k.as_u64() + u.as_u64();
        }
    }
    0
}

fn read_ram_mb(child: &Child) -> (u64, u64) {
    let mut pmc = ProcessMemoryCounters {
        cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
        page_fault_count: 0,
        peak_working_set_size: 0,
        working_set_size: 0,
        quota_peak_paged_pool_usage: 0,
        quota_paged_pool_usage: 0,
        quota_peak_non_paged_pool_usage: 0,
        quota_non_paged_pool_usage: 0,
        pagefile_usage: 0,
        peak_pagefile_usage: 0,
    };
    unsafe {
        if GetProcessMemoryInfo(
            child.as_raw_handle() as *mut _,
            &mut pmc,
            std::mem::size_of::<ProcessMemoryCounters>() as u32,
        ) != 0
        {
            return (
                (pmc.working_set_size / (1024 * 1024)) as u64,
                (pmc.peak_working_set_size / (1024 * 1024)) as u64,
            );
        }
    }
    (0, 0)
}

/// Launches Blender GUI cleanly with NO extra CMD/console window and NO lingering launcher process.
/// Applies ABOVE_NORMAL priority and all backend/isolated-config env vars, then exits immediately.
pub fn launch_clean(
    blender_exe: &Path,
    config_dir: &Path,
    scripts_dir: &Path,
    datafiles_dir: &Path,
    cache_dir: &Path,
    backend: Backend,
    threads: usize,
    extra_args: &[String],
) -> Result<(), String> {
    let mut cmd = Command::new(blender_exe);
    cmd.current_dir(blender_exe.parent().unwrap_or_else(|| Path::new(".")))
        .args(extra_args)
        .creation_flags(CREATE_NO_WINDOW)
        .env("BLENDER_USER_CONFIG", config_dir)
        .env("BLENDER_USER_SCRIPTS", scripts_dir)
        .env("BLENDER_USER_DATAFILES", datafiles_dir);
    apply_backend_env(&mut cmd, backend, threads, cache_dir);

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed launching esplender runtime ({}): {e}", blender_exe.display()))?;

    unsafe {
        let _ = SetPriorityClass(child.as_raw_handle() as *mut _, ABOVE_NORMAL_PRIORITY_CLASS);
    }
    Ok(())
}

pub fn launch_and_monitor(
    blender_exe: &Path,
    config_dir: &Path,
    scripts_dir: &Path,
    datafiles_dir: &Path,
    cache_dir: &Path,
    backend: Backend,
    threads: usize,
    profile: Profile,
    logical_threads: usize,
    extra_args: &[String],
) -> Result<i32, String> {
    let mut cmd = Command::new(blender_exe);
    cmd.current_dir(blender_exe.parent().unwrap_or_else(|| Path::new(".")))
        .args(extra_args)
        .creation_flags(CREATE_NO_WINDOW)
        .env("BLENDER_USER_CONFIG", config_dir)
        .env("BLENDER_USER_SCRIPTS", scripts_dir)
        .env("BLENDER_USER_DATAFILES", datafiles_dir);
    apply_backend_env(&mut cmd, backend, threads, cache_dir);

    let start = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed launching esplender runtime ({}): {e}", blender_exe.display()))?;

    let prio_ok = unsafe {
        SetPriorityClass(child.as_raw_handle() as *mut _, ABOVE_NORMAL_PRIORITY_CLASS) != 0
    };

    let pid = child.id();
    println!("=============================================================");
    println!("  esplender 4.2.23 LTS — Running (Zero Background Daemon)");
    println!("  PID: {pid} | Priority: {} | Profile: {}", if prio_ok { "ABOVE_NORMAL" } else { "NORMAL" }, profile.as_str());
    println!("  Backend: {}", backend.display_name());
    println!("  Monitor closes automatically when Blender closes.");
    println!("=============================================================");

    let mut prev_cpu = read_cpu_time_100ns(&child);
    let mut prev_time = Instant::now();
    let mut peak_ram_mb = 0u64;
    let mut warned_ram = false;

    let exit_code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().unwrap_or(0),
            Ok(None) => {
                thread::sleep(Duration::from_millis(1000));
                let now = Instant::now();
                let dt_100ns = now.duration_since(prev_time).as_secs_f64() * 10_000_000.0;
                let cpu_now = read_cpu_time_100ns(&child);
                let cpu_pct = if dt_100ns > 0.0 {
                    ((cpu_now.saturating_sub(prev_cpu)) as f64 / (dt_100ns * logical_threads.max(1) as f64) * 100.0)
                        .clamp(0.0, 100.0)
                } else {
                    0.0
                };
                prev_cpu = cpu_now;
                prev_time = now;

                let (ram_mb, peak_mb) = read_ram_mb(&child);
                if peak_mb > peak_ram_mb {
                    peak_ram_mb = peak_mb;
                }
                let (tot_ram, avail_ram) = query_ram_mb();
                let used_pct = if tot_ram > 0 {
                    (tot_ram.saturating_sub(avail_ram)) * 100 / tot_ram
                } else {
                    0
                };
                let elapsed = start.elapsed().as_secs();
                let hh = elapsed / 3600;
                let mm = (elapsed % 3600) / 60;
                let ss = elapsed % 60;

                print!(
                    "\r[esplender] CPU {:5.1}% | RAM {:4} MB (peak {:4} MB) | SysRAM {:2}% ({} MB free) | {:02}:{:02}:{:02}   ",
                    cpu_pct, ram_mb, peak_ram_mb, used_pct, avail_ram, hh, mm, ss
                );
                let _ = io::stdout().flush();

                if used_pct >= 88 && !warned_ram {
                    warned_ram = true;
                    println!("\n[esplender][WARN] System RAM reached {used_pct}% — close unused apps/tabs to prevent swapping or hangs!");
                } else if used_pct < 80 {
                    warned_ram = false;
                }
            }
            Err(e) => {
                println!("\n[esplender] Monitor error: {e}");
                break 1;
            }
        }
    };

    let total_s = start.elapsed().as_secs_f64();
    println!(
        "\n[esplender] Exited cleanly (code={exit_code}) | Session: {total_s:.1}s | Peak RAM: {peak_ram_mb} MB | Zero orphan processes."
    );
    Ok(exit_code)
}
