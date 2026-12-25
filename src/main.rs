// esplender 4.2.23 LTS — Standalone Windowless 100% Rust App/Installer,
// Cross-Device OpenGL/D3D12/Mesa Engine & Anti-Lag Viewport Optimizer.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod benchmark;
mod bootstrap;
mod hardware;
mod mesa;
mod monitor;
mod optimizer;
mod win32_gl;

use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use bootstrap::{
    auto_profile_for_hw, create_shortcuts, ensure_installed_exe, ensure_portable_blender,
    resolve_install_root, uninstall_app, APP_NAME,
};
use hardware::{detect_hardware, print_report, Backend, Profile};

const OPT_VER: u32 = 2;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
const MB_ICONERROR: u32 = 0x0000_0010;

#[link(name = "kernel32")]
extern "system" {
    fn AttachConsole(dw_process_id: u32) -> i32;
    fn AllocConsole() -> i32;
    fn FreeConsole() -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(
        hwnd: *mut std::ffi::c_void,
        text: *const u16,
        caption: *const u16,
        utype: u32,
    ) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn show_error_dialog(msg: &str) {
    let text = to_wide(msg);
    let title = to_wide(APP_NAME);
    unsafe {
        let _ = MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR);
    }
}

#[derive(Debug)]
struct Cli {
    backend_override: Option<Backend>,
    profile_explicit: bool,
    profile: Profile,
    threads_override: Option<usize>,
    blender_override: Option<PathBuf>,
    do_probe: bool,
    do_setup: bool,
    do_bench: bool,
    do_bench_compare: bool,
    do_shortcut: bool,
    no_shortcut: bool,
    do_monitor: bool,
    do_uninstall: bool,
    no_launch: bool,
    show_help: bool,
    extra_args: Vec<String>,
}

fn parse_backend(s: &str) -> Option<Backend> {
    match s.trim().to_ascii_lowercase().as_str() {
        "auto" => None,
        "native" | "gpu" | "opengl" => Some(Backend::Native),
        "d3d12" | "warp" | "dx12" => Some(Backend::D3d12Warp),
        "llvmpipe" | "llvm" | "cpu" => Some(Backend::LlvmPipe),
        _ => None,
    }
}

fn parse_args() -> Cli {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut cli = Cli {
        backend_override: None,
        profile_explicit: false,
        profile: Profile::Balanced,
        threads_override: None,
        blender_override: None,
        do_probe: false,
        do_setup: false,
        do_bench: false,
        do_bench_compare: false,
        do_shortcut: false,
        no_shortcut: false,
        do_monitor: false,
        do_uninstall: false,
        no_launch: false,
        show_help: false,
        extra_args: Vec::new(),
    };

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => cli.show_help = true,
            "--probe" => cli.do_probe = true,
            "--setup" => cli.do_setup = true,
            "--bench" => cli.do_bench = true,
            "--bench-compare" => cli.do_bench_compare = true,
            "--create-shortcut" => cli.do_shortcut = true,
            "--no-shortcut" => cli.no_shortcut = true,
            "--monitor" => cli.do_monitor = true,
            "--uninstall" => cli.do_uninstall = true,
            "--no-launch" => cli.no_launch = true,
            "--backend" => {
                if i + 1 < args.len() {
                    i += 1;
                    cli.backend_override = parse_backend(&args[i]);
                }
            }
            "--profile" => {
                if i + 1 < args.len() {
                    i += 1;
                    if let Some(p) = Profile::from_str(&args[i]) {
                        cli.profile = p;
                        cli.profile_explicit = true;
                    }
                }
            }
            "--threads" => {
                if i + 1 < args.len() {
                    i += 1;
                    cli.threads_override = args[i].parse::<usize>().ok().filter(|&n| n > 0);
                }
            }
            "--blender" => {
                if i + 1 < args.len() {
                    i += 1;
                    cli.blender_override = Some(PathBuf::from(&args[i]));
                }
            }
            other => cli.extra_args.push(other.to_string()),
        }
        i += 1;
    }
    cli
}

fn is_blender_42(exe: &Path) -> bool {
    exe.is_file()
        && exe
            .parent()
            .map(|d| d.join("4.2").is_dir())
            .unwrap_or(false)
}

fn reg_find_blender() -> Option<PathBuf> {
    for root in [
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    ] {
        if let Ok(out) = Command::new("reg.exe")
            .args(["query", root, "/s", "/v", "InstallLocation"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.to_ascii_lowercase().contains("blender") {
                    if let Some(pos) = line.find("REG_SZ") {
                        let p = PathBuf::from(line[pos + 6..].trim()).join("blender.exe");
                        if is_blender_42(&p) {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }
    None
}

fn find_existing_blender(root: &Path, override_path: Option<&PathBuf>) -> Option<PathBuf> {
    if let Some(p) = override_path {
        if p.is_file() {
            return Some(p.clone());
        }
    }
    let isolated = root.join("runtime").join("blender").join("blender.exe");
    if is_blender_42(&isolated) {
        return Some(isolated);
    }
    let saved = root.join("runtime").join("blender_path.txt");
    if let Ok(txt) = fs::read_to_string(&saved) {
        let p = PathBuf::from(txt.trim());
        if is_blender_42(&p) {
            return Some(p);
        }
    }
    if let Some(p) = reg_find_blender() {
        return Some(p);
    }
    for candidate in [
        r"C:\Program Files\Blender Foundation\Blender 4.2\blender.exe",
        r"C:\HDD\Program Files\Blender Foundation\Blender 4.2\blender.exe",
        r"D:\Program Files\Blender Foundation\Blender 4.2\blender.exe",
    ] {
        let p = PathBuf::from(candidate);
        if is_blender_42(&p) {
            return Some(p);
        }
    }
    None
}

fn save_state(state_file: &Path, backend: Backend, profile: Profile, threads: usize) {
    let content = format!(
        "backend={}\nprofile={}\nthreads={}\nopt_ver={}\n",
        backend.as_str(),
        profile.as_str(),
        threads,
        OPT_VER
    );
    if let Some(p) = state_file.parent() {
        let _ = fs::create_dir_all(p);
    }
    let _ = fs::write(state_file, content);
}

fn load_state(state_file: &Path) -> (Option<Backend>, Option<Profile>, Option<usize>, u32) {
    let Ok(txt) = fs::read_to_string(state_file) else {
        return (None, None, None, 0);
    };
    let (mut b, mut p, mut t, mut ver) = (None, None, None, 0u32);
    for line in txt.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "backend" => b = parse_backend(v),
                "profile" => p = Profile::from_str(v),
                "threads" => t = v.trim().parse().ok(),
                "opt_ver" => ver = v.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    (b, p, t, ver)
}

fn fail(msg: &str, code: i32, has_console: bool, allocated_console: bool) -> ! {
    if has_console {
        eprintln!("[esplender][ERROR] {msg}");
        if allocated_console {
            bootstrap::pause_before_exit();
        }
    } else {
        show_error_dialog(msg);
    }
    std::process::exit(code);
}

fn print_help() {
    println!("{APP_NAME} — Windowless Standalone 100% Rust Launcher, Auto-Installer & Optimizer");
    println!();
    println!("Just double-click esplender 4.2.23 LTS.exe — opens Blender cleanly with NO CMD window,");
    println!("NO lingering background process, and NO separate Blender install required!");
    println!();
    println!("USAGE:");
    println!("  esplender [OPTIONS] [file.blend ...]");
    println!();
    println!("OPTIONS:");
    println!("  --probe                  Show CPU/RAM/GPU/Native OpenGL compatibility report");
    println!("  --setup                  Re-run setup (backend + optimized isolated config)");
    println!("  --profile <p>            ultra | balanced | quality (auto-selected on first run)");
    println!("  --backend <b>            auto | native | d3d12 | llvmpipe");
    println!("  --threads <N>            llvmpipe thread count (auto-tuned to avoid UI stalls)");
    println!("  --blender <path>         Use a custom blender.exe instead of auto-provisioning");
    println!("  --monitor                Keep foreground console open with live CPU/RAM monitor");
    println!("  --bench                  Run real Viewport FPS + Workbench + EEVEE Next + Cycles bench");
    println!("  --bench-compare          Compare factory stock vs optimized esplender profile");
    println!("  --create-shortcut        Create Desktop & Start Menu shortcuts");
    println!("  --no-shortcut            Skip automatic shortcut creation on first run");
    println!("  --no-launch              Finish setup/actions without launching Blender GUI");
    println!("  --uninstall              Remove shortcuts and isolated runtime files");
    println!("  --help                   Show this help");
}

fn main() {
    let cli = parse_args();
    let wants_cli_output = cli.show_help
        || cli.do_probe
        || cli.do_setup
        || cli.do_bench
        || cli.do_bench_compare
        || cli.do_monitor
        || cli.do_uninstall
        || cli.no_launch;

    let mut has_console = false;
    let mut allocated_console = false;
    if wants_cli_output {
        unsafe {
            has_console = AttachConsole(ATTACH_PARENT_PROCESS) != 0;
        }
    }

    if cli.show_help {
        print_help();
        return;
    }

    let current_exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let exe_dir = current_exe.parent().unwrap_or_else(|| Path::new("."));
    let (root, should_copy_exe) = resolve_install_root(&current_exe);

    // Best-effort cleanup of any previous in-place updated executable backup
    let old_bak = root.join("esplender 4.2.23 LTS.exe.old");
    if old_bak.is_file() {
        let _ = fs::remove_file(&old_bak);
    }

    if cli.do_uninstall {
        if let Err(e) = uninstall_app(&root) {
            fail(&e, 7, has_console, false);
        }
        return;
    }

    let hw = detect_hardware();
    if cli.do_probe {
        print_report(&hw);
        return;
    }

    let installed_exe = ensure_installed_exe(&current_exe, &root, should_copy_exe);
    let runtime = root.join("runtime");
    let config_dir = runtime.join("config");
    let scripts_dir = runtime.join("scripts");
    let datafiles_dir = runtime.join("datafiles");
    let cache_dir = runtime.join("cache");
    let mesa_dir = runtime.join("mesa");
    let state_file = runtime.join("esplender.cfg");

    let (saved_b, saved_p, saved_t, saved_opt_ver) = load_state(&state_file);
    let needs_upgrade = saved_opt_ver < OPT_VER;
    let backend = cli
        .backend_override
        .or(saved_b)
        .unwrap_or(hw.recommended_backend);
    let threads = cli.threads_override.unwrap_or_else(|| {
        if needs_upgrade {
            hw.recommended_threads
        } else {
            saved_t.unwrap_or(hw.recommended_threads)
        }
    });
    let profile = if cli.profile_explicit {
        cli.profile
    } else {
        saved_p.unwrap_or_else(|| auto_profile_for_hw(&hw))
    };

    let existing_blender = find_existing_blender(&root, cli.blender_override.as_ref());
    let first_run_missing_blender = existing_blender.is_none();

    // Temporarily show a progress console ONLY during one-time download/first-time setup.
    if first_run_missing_blender && !has_console {
        unsafe {
            if AllocConsole() != 0 {
                has_console = true;
                allocated_console = true;
            }
        }
    }

    let blender_exe = match existing_blender {
        Some(p) => p,
        None => match ensure_portable_blender(exe_dir, &root) {
            Ok(p) => p,
            Err(e) => fail(&e, 1, has_console, allocated_console),
        },
    };

    let blender_dir = blender_exe.parent().unwrap_or_else(|| Path::new("."));
    let isolated_copy = root.join("runtime").join("blender").join("blender.exe");
    let is_isolated_copy = blender_exe == isolated_copy;
    let first_run = !config_dir.join("userpref.blend").is_file()
        || !config_dir.join("startup.blend").is_file();

    let need_setup = cli.do_setup
        || first_run
        || needs_upgrade
        || cli.backend_override.is_some()
        || cli.profile_explicit;

    if need_setup {
        if has_console {
            print_report(&hw);
        }
        if is_isolated_copy {
            if let Err(e) = mesa::apply_backend_to_app(blender_dir, &mesa_dir, backend) {
                fail(&format!("Backend setup failed: {e}"), 2, has_console, allocated_console);
            }
        } else if backend.is_software()
            && !mesa::has_mesa_dlls(blender_dir, matches!(backend, Backend::D3d12Warp))
        {
            if has_console {
                println!(
                    "[esplender][NOTE] Using external Blender copy; ensuring Mesa DLLs inside {}",
                    blender_dir.display()
                );
            }
            if let Err(e) = mesa::apply_backend_to_app(blender_dir, &mesa_dir, backend) {
                fail(&format!("Mesa setup failed: {e}"), 2, has_console, allocated_console);
            }
        }

        if let Err(e) = optimizer::apply_optimization(
            &blender_exe,
            &config_dir,
            &scripts_dir,
            &datafiles_dir,
            &cache_dir,
            &hw,
            backend,
            threads,
            profile,
        ) {
            fail(&format!("Optimization failed: {e}"), 3, has_console, allocated_console);
        }
        save_state(&state_file, backend, profile, threads);
    }

    if cli.do_shortcut || (first_run && !cli.no_shortcut) {
        if let Err(e) = create_shortcuts(&installed_exe, &blender_exe, &root) {
            if cli.do_shortcut {
                fail(&e, 4, has_console, allocated_console);
            }
        }
    }

    if cli.do_bench_compare {
        let _ = benchmark::run_benchmark(
            &blender_exe,
            &config_dir,
            &scripts_dir,
            &datafiles_dir,
            &cache_dir,
            backend,
            threads,
            true,
            "STOCK factory-startup",
        );
        let _ = benchmark::run_benchmark(
            &blender_exe,
            &config_dir,
            &scripts_dir,
            &datafiles_dir,
            &cache_dir,
            backend,
            threads,
            false,
            &format!("esplender {}", profile.as_str()),
        );
        return;
    }

    if cli.do_bench {
        if let Err(e) = benchmark::run_benchmark(
            &blender_exe,
            &config_dir,
            &scripts_dir,
            &datafiles_dir,
            &cache_dir,
            backend,
            threads,
            false,
            &format!("esplender {} / {}", profile.as_str(), backend.as_str()),
        ) {
            fail(&e, 5, has_console, false);
        }
        return;
    }

    if cli.no_launch {
        if has_console {
            println!("[esplender] Setup complete (--no-launch). Install dir: {}", root.display());
        }
        return;
    }

    // Close temporary first-run setup console cleanly so only Blender's window stays open!
    if allocated_console {
        unsafe {
            let _ = FreeConsole();
        }
    }

    if cli.do_monitor {
        match monitor::launch_and_monitor(
            &blender_exe,
            &config_dir,
            &scripts_dir,
            &datafiles_dir,
            &cache_dir,
            backend,
            threads,
            profile,
            hw.logical_threads,
            &cli.extra_args,
        ) {
            Ok(code) => std::process::exit(code),
            Err(e) => fail(&e, 6, has_console, false),
        }
    } else {
        if let Err(e) = monitor::launch_clean(
            &blender_exe,
            &config_dir,
            &scripts_dir,
            &datafiles_dir,
            &cache_dir,
            backend,
            threads,
            &cli.extra_args,
        ) {
            fail(&e, 6, false, false);
        }
    }
}
