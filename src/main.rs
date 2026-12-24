// esplender 4.2.23 LTS — 100% Rust Launcher, Cross-Device OpenGL/D3D12/Mesa Engine,
// Advanced Anti-Lag Viewport Optimizer & Zero-Daemon Live Foreground Monitor.

mod benchmark;
mod hardware;
mod mesa;
mod monitor;
mod optimizer;
mod win32_gl;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use hardware::{detect_hardware, print_report, Backend, Profile};

const APP_NAME: &str = "esplender 4.2.23 LTS";

#[derive(Debug)]
struct Cli {
    backend_override: Option<Backend>,
    profile: Profile,
    threads_override: Option<usize>,
    blender_override: Option<PathBuf>,
    do_probe: bool,
    do_setup: bool,
    do_bench: bool,
    do_bench_compare: bool,
    do_shortcut: bool,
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
        profile: Profile::Balanced,
        threads_override: None,
        blender_override: None,
        do_probe: false,
        do_setup: false,
        do_bench: false,
        do_bench_compare: false,
        do_shortcut: false,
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

fn app_root() -> PathBuf {
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let dir = exe.parent().unwrap_or_else(|| Path::new("."));
    // If running from target\release\, step up 2 levels to the project root
    if dir.ends_with("release") || dir.ends_with("debug") {
        if let Some(target_dir) = dir.parent() {
            if target_dir.ends_with("target") {
                if let Some(root) = target_dir.parent() {
                    return root.to_path_buf();
                }
            }
        }
    }
    dir.to_path_buf()
}

fn reg_find_blender() -> Option<PathBuf> {
    for root in [
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    ] {
        if let Ok(out) = Command::new("reg.exe").args(["query", root, "/s", "/v", "InstallLocation"]).output() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.to_ascii_lowercase().contains("blender") {
                    if let Some(pos) = line.find("REG_SZ") {
                        let p = PathBuf::from(line[pos + 6..].trim()).join("blender.exe");
                        if p.is_file() {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }
    None
}

fn find_blender_exe(root: &Path, override_path: Option<&PathBuf>) -> Option<PathBuf> {
    if let Some(p) = override_path {
        if p.is_file() {
            return Some(p.clone());
        }
    }
    // 1. Prefer esplender's own isolated portable copy
    let isolated = root.join("runtime").join("blender").join("blender.exe");
    if isolated.is_file() {
        return Some(isolated);
    }
    // 2. Saved path in runtime\blender_path.txt
    let saved = root.join("runtime").join("blender_path.txt");
    if let Ok(txt) = fs::read_to_string(&saved) {
        let p = PathBuf::from(txt.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    // 3. Registry discovery (works on any user's Windows PC!)
    if let Some(p) = reg_find_blender() {
        return Some(p);
    }
    // 4. Common install paths
    for candidate in [
        r"C:\Program Files\Blender Foundation\Blender 4.2\blender.exe",
        r"C:\HDD\Program Files\Blender Foundation\Blender 4.2\blender.exe",
        r"D:\Program Files\Blender Foundation\Blender 4.2\blender.exe",
    ] {
        let p = PathBuf::from(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn create_desktop_shortcut(esplender_exe: &Path, icon_exe: &Path, root: &Path) -> Result<(), String> {
    let ps = format!(
        r#"$ws=New-Object -ComObject WScript.Shell; $d=[Environment]::GetFolderPath('Desktop'); $sc=$ws.CreateShortcut((Join-Path $d '{name}.lnk')); $sc.TargetPath='{target}'; $sc.WorkingDirectory='{wd}'; $sc.IconLocation='{icon},0'; $sc.Description='{name} — Fast Rust-powered isolated Blender 4.2.23 LTS'; $sc.Save(); Write-Host ('[esplender] Shortcut created: ' + $sc.FullName)"#,
        name = APP_NAME,
        target = esplender_exe.display().to_string().replace('\'', "''"),
        wd = root.display().to_string().replace('\'', "''"),
        icon = icon_exe.display().to_string().replace('\'', "''"),
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
        .status()
        .map_err(|e| format!("Failed creating shortcut: {e}"))?;
    if !status.success() {
        return Err("PowerShell shortcut creation failed.".into());
    }
    Ok(())
}

fn save_state(state_file: &Path, backend: Backend, profile: Profile, threads: usize) {
    let content = format!(
        "backend={}\nprofile={}\nthreads={}\n",
        backend.as_str(),
        profile.as_str(),
        threads
    );
    if let Some(p) = state_file.parent() {
        let _ = fs::create_dir_all(p);
    }
    let _ = fs::write(state_file, content);
}

fn load_state(state_file: &Path) -> (Option<Backend>, Option<Profile>, Option<usize>) {
    let Ok(txt) = fs::read_to_string(state_file) else {
        return (None, None, None);
    };
    let (mut b, mut p, mut t) = (None, None, None);
    for line in txt.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "backend" => b = parse_backend(v),
                "profile" => p = Profile::from_str(v),
                "threads" => t = v.trim().parse().ok(),
                _ => {}
            }
        }
    }
    (b, p, t)
}

fn print_help() {
    println!("{APP_NAME} — 100% Rust Launcher, Auto OpenGL/D3D12/Mesa & Viewport Optimizer");
    println!();
    println!("USAGE:");
    println!("  esplender [OPTIONS] [file.blend ...]");
    println!();
    println!("OPTIONS:");
    println!("  --probe                  Show CPU/RAM/GPU/Native OpenGL compatibility report");
    println!("  --setup                  Run setup (deploy backend + save optimized isolated config)");
    println!("  --profile <p>            ultra | balanced (default) | quality");
    println!("  --backend <b>            auto | native | d3d12 | llvmpipe");
    println!("  --threads <N>            llvmpipe thread count (auto-tuned by default)");
    println!("  --blender <path>         Custom path to blender.exe");
    println!("  --bench                  Run real Viewport FPS + Workbench + EEVEE Next + Cycles bench");
    println!("  --bench-compare          Compare factory stock vs optimized esplender profile");
    println!("  --create-shortcut        Create '{APP_NAME}' shortcut on Desktop");
    println!("  --no-launch              Do setup/actions only, don't start Blender GUI");
    println!("  --help                   Show this help");
}

fn main() {
    let cli = parse_args();
    if cli.show_help {
        print_help();
        return;
    }

    let root = app_root();
    let runtime = root.join("runtime");
    let config_dir = runtime.join("config");
    let scripts_dir = runtime.join("scripts");
    let datafiles_dir = runtime.join("datafiles");
    let cache_dir = runtime.join("cache");
    let mesa_dir = runtime.join("mesa");
    let state_file = runtime.join("esplender.cfg");

    let hw = detect_hardware();
    if cli.do_probe {
        print_report(&hw);
        return;
    }

    let (saved_b, saved_p, saved_t) = load_state(&state_file);
    let backend = cli.backend_override.or(saved_b).unwrap_or(hw.recommended_backend);
    let threads = cli.threads_override.or(saved_t).unwrap_or(hw.recommended_threads);
    let profile = if env::args().any(|a| a == "--profile") {
        cli.profile
    } else {
        saved_p.unwrap_or(Profile::Balanced)
    };

    let Some(blender_exe) = find_blender_exe(&root, cli.blender_override.as_ref()) else {
        eprintln!("[esplender][ERROR] Could not locate Blender 4.2.23 LTS (blender.exe).");
        eprintln!("  Install Blender 4.2.23 LTS, copy it into {},", root.join("runtime").join("blender").display());
        eprintln!("  or run: esplender --blender \"C:\\path\\to\\blender.exe\" --setup");
        std::process::exit(1);
    };

    let blender_dir = blender_exe.parent().unwrap_or_else(|| Path::new("."));
    let isolated_copy = root.join("runtime").join("blender").join("blender.exe");
    let is_isolated_copy = blender_exe == isolated_copy;
    let first_run = !config_dir.join("userpref.blend").is_file() || !config_dir.join("startup.blend").is_file();

    if cli.do_setup || first_run || cli.backend_override.is_some() {
        print_report(&hw);
        // Only deploy Mesa DLLs automatically into esplender's own isolated copy (never hijack user's original Blender!)
        if is_isolated_copy {
            if let Err(e) = mesa::apply_backend_to_app(blender_dir, &mesa_dir, backend) {
                eprintln!("[esplender][ERROR] Backend setup failed: {e}");
                std::process::exit(2);
            }
        } else if backend.is_software() && !mesa::has_mesa_dlls(blender_dir, matches!(backend, Backend::D3d12Warp)) {
            println!("[esplender][NOTE] Using external Blender copy; ensuring Mesa DLLs inside {}", blender_dir.display());
            if let Err(e) = mesa::apply_backend_to_app(blender_dir, &mesa_dir, backend) {
                eprintln!("[esplender][ERROR] Mesa setup failed: {e}");
                std::process::exit(2);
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
            eprintln!("[esplender][ERROR] Optimization failed: {e}");
            std::process::exit(3);
        }
        save_state(&state_file, backend, profile, threads);
    }

    if cli.do_shortcut {
        let self_exe = env::current_exe().unwrap_or_else(|_| root.join(format!("{APP_NAME}.exe")));
        if let Err(e) = create_desktop_shortcut(&self_exe, &blender_exe, &root) {
            eprintln!("[esplender][ERROR] {e}");
            std::process::exit(4);
        }
    }

    if cli.do_bench_compare {
        let _ = benchmark::run_benchmark(
            &blender_exe, &config_dir, &scripts_dir, &datafiles_dir, &cache_dir,
            backend, threads, true, "STOCK factory-startup",
        );
        let _ = benchmark::run_benchmark(
            &blender_exe, &config_dir, &scripts_dir, &datafiles_dir, &cache_dir,
            backend, threads, false, &format!("esplender {}", profile.as_str()),
        );
        return;
    }

    if cli.do_bench {
        if let Err(e) = benchmark::run_benchmark(
            &blender_exe, &config_dir, &scripts_dir, &datafiles_dir, &cache_dir,
            backend, threads, false, &format!("esplender {} / {}", profile.as_str(), backend.as_str()),
        ) {
            eprintln!("[esplender][ERROR] {e}");
            std::process::exit(5);
        }
        return;
    }

    if cli.no_launch {
        println!("[esplender] Setup complete (--no-launch).");
        return;
    }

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
        Err(e) => {
            eprintln!("[esplender][ERROR] {e}");
            std::process::exit(6);
        }
    }
}
