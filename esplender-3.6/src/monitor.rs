// Windowless launcher (default) + optional live foreground monitor (--monitor) for esplender 3.6.23 LTS.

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
    let (mut c, mut e, mut k, mut u) = (
        FileTime { low: 0, high: 0 },
        FileTime { low: 0, high: 0 },
        FileTime { low: 0, high: 0 },
        FileTime { low: 0, high: 0 },
    );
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
        .map_err(|e| format!("Failed launching Blender 3.6 ({}): {e}", blender_exe.display()))?;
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

    let _start = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed launching Blender 3.6: {e}"))?;
    unsafe {
        let _ = SetPriorityClass(child.as_raw_handle() as *mut _, ABOVE_NORMAL_PRIORITY_CLASS);
    }
    println!(
        "[esplender 3.6] PID {} | ABOVE_NORMAL | profile={} | backend={}",
        child.id(),
        profile.as_str(),
        backend.display_name()
    );

    let mut prev_cpu = read_cpu_time_100ns(&child);
    let mut prev_time = Instant::now();
    let mut peak_ram_mb = 0u64;
    let mut warned_ram = false;

    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code().unwrap_or(0),
            Ok(None) => {
                thread::sleep(Duration::from_millis(1000));
                let now = Instant::now();
                let dt = now.duration_since(prev_time).as_secs_f64() * 10_000_000.0;
                let cpu_now = read_cpu_time_100ns(&child);
                let pct = if dt > 0.0 {
                    (cpu_now.saturating_sub(prev_cpu) as f64 / (dt * logical_threads.max(1) as f64) * 100.0)
                        .clamp(0.0, 100.0)
                } else {
                    0.0
                };
                prev_cpu = cpu_now;
                prev_time = now;
                let (ram, peak) = read_ram_mb(&child);
                peak_ram_mb = peak_ram_mb.max(peak);
                let (tot, avail) = query_ram_mb();
                let used = if tot > 0 { tot.saturating_sub(avail) * 100 / tot } else { 0 };
                print!(
                    "\r[esplender 3.6] CPU {:5.1}% | RAM {:4} MB (peak {:4} MB) | SysRAM {:2}% ({} MB free)   ",
                    pct, ram, peak_ram_mb, used, avail
                );
                let _ = io::stdout().flush();
                if used >= 88 && !warned_ram {
                    warned_ram = true;
                    println!("\n[esplender 3.6][WARN] System RAM hit {used}% — close unused apps to avoid hangs!");
                } else if used < 80 {
                    warned_ram = false;
                }
            }
            Err(_) => break 1,
        }
    };
    println!("\n[esplender 3.6] Exited (code={code}) | Peak RAM: {peak_ram_mb} MB");
    Ok(code)
}
