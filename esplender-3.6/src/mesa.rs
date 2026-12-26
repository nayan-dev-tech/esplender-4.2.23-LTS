// Mesa3D fallback manager for esplender 3.6.23 LTS.
// On OpenGL 3.3+ GPUs (including Intel HD Graphics 4000!), Backend::Native is used directly
// and NO Mesa3D DLLs are ever downloaded or deployed!

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::hardware::Backend;

const MESA_FALLBACK_URL: &str =
    "https://github.com/pal1000/mesa-dist-win/releases/download/26.3.2/mesa3d-26.3.2-release-msvc.7z";

pub fn has_mesa_dlls(dir: &Path, need_dxil: bool) -> bool {
    let ok_core = dir.join("opengl32.dll").is_file() && dir.join("libgallium_wgl.dll").is_file();
    if need_dxil {
        ok_core && dir.join("dxil.dll").is_file()
    } else {
        ok_core
    }
}

pub fn ensure_mesa_runtime(mesa_cache_dir: &Path, need_dxil: bool) -> Result<PathBuf, String> {
    let x64_dir = mesa_cache_dir.join("x64");
    if has_mesa_dlls(&x64_dir, need_dxil) {
        return Ok(x64_dir);
    }

    fs::create_dir_all(&x64_dir).map_err(|e| format!("Failed creating Mesa cache dir: {e}"))?;
    let archive = mesa_cache_dir.join("mesa-release-msvc.7z");
    let extract_dir = mesa_cache_dir.join("_extract");

    println!("[esplender 3.6] Downloading official Mesa3D fallback (pal1000/mesa-dist-win)...");
    let ps_script = format!(
        r#"$ErrorActionPreference='Stop'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; $url='{fallback}'; try {{ $r=Invoke-RestMethod -Uri 'https://api.github.com/repos/pal1000/mesa-dist-win/releases/latest' -Headers @{{'User-Agent'='esplender-3-6'}}; $a=$r.assets | Where-Object {{ $_.name -like 'mesa3d-*-release-msvc.7z' }} | Select-Object -First 1; if ($a) {{ $url=$a.browser_download_url }} }} catch {{}}; Invoke-WebRequest -Uri $url -OutFile '{archive}' -UseBasicParsing"#,
        fallback = MESA_FALLBACK_URL,
        archive = archive.display().to_string().replace('\'', "''"),
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_script])
        .status()
        .map_err(|e| format!("Failed launching PowerShell for Mesa download: {e}"))?;
    if !status.success() || !archive.is_file() {
        return Err("Failed to download Mesa3D archive.".into());
    }

    let _ = fs::remove_dir_all(&extract_dir);
    fs::create_dir_all(&extract_dir).map_err(|e| format!("Failed creating extract dir: {e}"))?;

    let tar_status = Command::new("tar.exe")
        .args([
            "-xf",
            &archive.to_string_lossy(),
            "-C",
            &extract_dir.to_string_lossy(),
            "x64/opengl32.dll",
            "x64/libgallium_wgl.dll",
            "x64/dxil.dll",
        ])
        .status()
        .map_err(|e| format!("Failed launching tar.exe: {e}"))?;
    if !tar_status.success() {
        return Err("tar.exe failed extracting Mesa3D archive.".into());
    }

    for f in ["opengl32.dll", "libgallium_wgl.dll", "dxil.dll"] {
        let src = extract_dir.join("x64").join(f);
        let dst = x64_dir.join(f);
        if src.is_file() {
            fs::copy(&src, &dst).map_err(|e| format!("Failed copying {f}: {e}"))?;
        }
    }
    let _ = fs::remove_dir_all(&extract_dir);
    let _ = fs::remove_file(&archive);
    Ok(x64_dir)
}

fn deploy_file_if_needed(src: &Path, dst: &Path, label: &str) -> Result<(), String> {
    let src_len = fs::metadata(src)
        .map_err(|e| format!("Missing source {label}: {e}"))?
        .len();
    if let Ok(meta) = fs::metadata(dst) {
        if meta.len() == src_len {
            return Ok(());
        }
    }
    match fs::copy(src, dst) {
        Ok(_) => Ok(()),
        Err(e) if e.raw_os_error() == Some(32) && dst.is_file() => {
            println!("[esplender 3.6] {label} already in use by running Blender; keeping existing copy.");
            Ok(())
        }
        Err(e) => Err(format!("Failed deploying {label}: {e}")),
    }
}

pub fn apply_backend_to_app(
    blender_dir: &Path,
    mesa_cache_dir: &Path,
    backend: Backend,
) -> Result<(), String> {
    match backend {
        Backend::Native => {
            for f in ["opengl32.dll", "libgallium_wgl.dll", "dxil.dll", "blender.exe.local"] {
                let p = blender_dir.join(f);
                if p.is_file() {
                    let _ = fs::remove_file(&p);
                }
            }
            println!("[esplender 3.6] Backend configured: Native Hardware GPU (Zero Mesa3D!)");
        }
        Backend::D3d12Warp | Backend::LlvmPipe => {
            let need_dxil = matches!(backend, Backend::D3d12Warp);
            let src = ensure_mesa_runtime(mesa_cache_dir, need_dxil)?;
            for f in ["opengl32.dll", "libgallium_wgl.dll"] {
                deploy_file_if_needed(&src.join(f), &blender_dir.join(f), f)?;
            }
            if need_dxil {
                deploy_file_if_needed(&src.join("dxil.dll"), &blender_dir.join("dxil.dll"), "dxil.dll")?;
            }
            let local_flag = blender_dir.join("blender.exe.local");
            if !local_flag.is_file() {
                fs::write(&local_flag, b"dummy\r\n")
                    .map_err(|e| format!("Failed writing blender.exe.local: {e}"))?;
            }
            println!("[esplender 3.6] Backend configured: {}", backend.display_name());
        }
    }
    Ok(())
}

pub fn apply_backend_env(cmd: &mut Command, backend: Backend, threads: usize, shader_cache: &Path) {
    let _ = fs::create_dir_all(shader_cache);
    cmd.env("MESA_SHADER_CACHE_DIR", shader_cache);
    match backend {
        Backend::Native => {
            cmd.env_remove("GALLIUM_DRIVER");
            cmd.env_remove("LIBGL_ALWAYS_SOFTWARE");
            cmd.env_remove("MESA_D3D12_DEFAULT_ADAPTER_NAME");
            cmd.env_remove("LP_NUM_THREADS");
        }
        Backend::D3d12Warp => {
            cmd.env("GALLIUM_DRIVER", "d3d12");
            cmd.env("LIBGL_ALWAYS_SOFTWARE", "true");
            cmd.env("MESA_D3D12_DEFAULT_ADAPTER_NAME", "WARP");
            cmd.env_remove("LP_NUM_THREADS");
        }
        Backend::LlvmPipe => {
            cmd.env("GALLIUM_DRIVER", "llvmpipe");
            cmd.env("LP_NUM_THREADS", threads.to_string());
            cmd.env_remove("LIBGL_ALWAYS_SOFTWARE");
            cmd.env_remove("MESA_D3D12_DEFAULT_ADAPTER_NAME");
        }
    }
}
