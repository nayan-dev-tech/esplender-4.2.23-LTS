// Zero-hassle portable Blender 3.6.23 LTS bootstrapper & Windows app installer.
// 100% pure Rust (zero crates). Never touches System32, Program Files, or Uninstall registry.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::hardware::{HardwareReport, Profile};

pub const APP_NAME: &str = "esplender 3.6.23 LTS";
pub const APP_DIR_NAME: &str = "esplender-3.6.23-LTS";
pub const INSTALLED_EXE_NAME: &str = "esplender 3.6.23 LTS.exe";

const BLENDER_ZIP_NAME: &str = "blender-3.6.23-windows-x64.zip";
const BLENDER_ZIP_URL: &str =
    "https://download.blender.org/release/Blender3.6/blender-3.6.23-windows-x64.zip";
// Official hash from https://download.blender.org/release/Blender3.6/blender-3.6.23.sha256
const BLENDER_ZIP_SHA256: &str =
    "e3296eba7eab32c2e5182459ec7614af32224eee2bd32c9d0a08ffd751c54f3b";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn is_transient_dir(dir: &Path) -> bool {
    let lower = dir.to_string_lossy().to_ascii_lowercase();
    lower.ends_with("\\downloads")
        || lower.ends_with("\\desktop")
        || lower.contains("\\downloads\\")
        || lower.contains("\\appdata\\local\\temp")
        || lower.contains("\\windows\\temp")
}

pub fn local_appdata_install_root() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(APP_DIR_NAME))
}

pub fn resolve_install_root(current_exe: &Path) -> (PathBuf, bool) {
    let exe_dir = current_exe.parent().unwrap_or_else(|| Path::new("."));
    if exe_dir.ends_with("release") || exe_dir.ends_with("debug") {
        if let Some(target_dir) = exe_dir.parent() {
            if target_dir.ends_with("target") {
                if let Some(root) = target_dir.parent() {
                    return (root.to_path_buf(), false);
                }
            }
        }
    }
    let local_runtime = exe_dir.join("runtime");
    if local_runtime.join("blender").join("blender.exe").is_file()
        || local_runtime.join("esplender.cfg").is_file()
    {
        return (exe_dir.to_path_buf(), false);
    }
    if is_transient_dir(exe_dir) {
        if let Some(install_root) = local_appdata_install_root() {
            return (install_root, true);
        }
    }
    (exe_dir.to_path_buf(), false)
}

pub fn ensure_installed_exe(current_exe: &Path, install_root: &Path, should_copy: bool) -> PathBuf {
    if !should_copy {
        return current_exe.to_path_buf();
    }
    let dst = install_root.join(INSTALLED_EXE_NAME);
    if same_path(current_exe, &dst) {
        return dst;
    }
    if fs::create_dir_all(install_root).is_ok() && fs::copy(current_exe, &dst).is_ok() {
        return dst;
    }
    current_exe.to_path_buf()
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

pub fn auto_profile_for_hw(hw: &HardwareReport) -> Profile {
    if hw.is_legacy_igpu || hw.recommended_backend.is_software() || hw.total_ram_mb <= 10_240 {
        Profile::Ultra
    } else {
        Profile::Balanced
    }
}

fn expand_env_percent(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '%') {
                let var_name: String = chars[i + 1..i + 1 + end].iter().collect();
                if let Ok(val) = env::var(&var_name) {
                    out.push_str(&val);
                    i += end + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn windows_downloads_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(up) = env::var("USERPROFILE") {
        dirs.push(PathBuf::from(up).join("Downloads"));
    }
    if let Ok(out) = Command::new("reg.exe")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders",
            "/v",
            "{374DE290-123F-4565-9164-39C4925E467B}",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            for marker in ["REG_EXPAND_SZ", "REG_SZ"] {
                if let Some(pos) = line.find(marker) {
                    let p = PathBuf::from(expand_env_percent(line[pos + marker.len()..].trim()));
                    if !dirs.iter().any(|d| same_path(d, &p)) {
                        dirs.push(p);
                    }
                }
            }
        }
    }
    dirs
}

fn find_local_asset(exe_dir: &Path, root: &Path, filename: &str) -> Option<PathBuf> {
    let mut candidates = vec![exe_dir.join(filename), root.join(filename)];
    for dl in windows_downloads_dirs() {
        candidates.push(dl.join(filename));
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn parse_certutil_sha256(output: &str) -> Option<String> {
    for line in output.lines() {
        let compact: String = line
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        if compact.len() == 64 && compact.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(compact);
        }
    }
    None
}

fn verify_sha256(file: &Path, expected_hex: &str) -> Result<(), String> {
    println!("[esplender 3.6] Verifying SHA-256 of {}...", file.display());
    let out = Command::new("certutil.exe")
        .args(["-hashfile", &file.to_string_lossy(), "SHA256"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed running certutil.exe: {e}"))?;
    if !out.status.success() {
        return Err("certutil.exe failed while computing SHA-256.".into());
    }
    let actual = parse_certutil_sha256(&String::from_utf8_lossy(&out.stdout))
        .ok_or_else(|| "Could not parse SHA-256 output.".to_string())?;
    if actual != expected_hex.to_ascii_lowercase() {
        return Err(format!("SHA-256 mismatch! expected={expected_hex} actual={actual}"));
    }
    println!("[esplender 3.6] SHA-256 verified OK.");
    Ok(())
}

fn download_blender_zip(dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating download dir: {e}"))?;
    }
    println!("[esplender 3.6] Downloading official Blender 3.6.23 LTS (~370 MB, one-time)...");
    println!("  Source: {BLENDER_ZIP_URL}");
    let curl_status = Command::new("curl.exe")
        .args([
            "-L", "--fail", "--retry", "3", "--retry-delay", "2", "--progress-bar", "-C", "-", "-o",
        ])
        .arg(dst)
        .arg(BLENDER_ZIP_URL)
        .status();
    if let Ok(st) = curl_status {
        if st.success() && dst.is_file() {
            return Ok(());
        }
    }
    println!("[esplender 3.6] Falling back to PowerShell download...");
    let ps = format!(
        r#"$ErrorActionPreference='Stop'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -Uri '{url}' -OutFile '{out}' -UseBasicParsing"#,
        url = BLENDER_ZIP_URL,
        out = dst.display().to_string().replace('\'', "''"),
    );
    let st = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
        .status()
        .map_err(|e| format!("Failed launching PowerShell download: {e}"))?;
    if !st.success() || !dst.is_file() {
        return Err("Failed downloading Blender 3.6.23 LTS from download.blender.org.".into());
    }
    Ok(())
}

fn find_blender_exe_recursive(dir: &Path, depth: usize) -> Option<PathBuf> {
    if depth > 4 {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file()
            && p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case("blender.exe"))
                .unwrap_or(false)
        {
            return Some(p);
        }
    }
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_blender_exe_recursive(&p, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

fn extract_zip_to_portable(zip_path: &Path, runtime_dir: &Path) -> Result<PathBuf, String> {
    let stage_dir = runtime_dir.join("_blender_stage");
    let target_dir = runtime_dir.join("blender");
    let _ = fs::remove_dir_all(&stage_dir);
    fs::create_dir_all(&stage_dir).map_err(|e| format!("Failed creating staging dir: {e}"))?;

    println!("[esplender 3.6] Extracting Blender 3.6.23 LTS into isolated runtime...");
    let st = Command::new("tar.exe")
        .args(["-xf"])
        .arg(zip_path)
        .args(["-C"])
        .arg(&stage_dir)
        .status()
        .map_err(|e| format!("Failed launching tar.exe: {e}"))?;
    if !st.success() {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err("tar.exe failed extracting Blender 3.6 zip.".into());
    }

    let found_exe = find_blender_exe_recursive(&stage_dir, 0)
        .ok_or_else(|| "blender.exe not found inside extracted archive.".to_string())?;
    let src_dir = found_exe
        .parent()
        .ok_or_else(|| "Invalid extracted Blender path.".to_string())?;
    if !src_dir.join("3.6").is_dir() {
        return Err("Extracted archive is missing the Blender 3.6 data directory.".into());
    }
    if target_dir.exists() {
        fs::remove_dir_all(&target_dir)
            .map_err(|e| format!("Failed clearing runtime\\blender: {e}"))?;
    }
    fs::rename(src_dir, &target_dir)
        .map_err(|e| format!("Failed moving Blender 3.6 into place: {e}"))?;
    let _ = fs::remove_dir_all(&stage_dir);
    Ok(target_dir.join("blender.exe"))
}

pub fn ensure_portable_blender(exe_dir: &Path, root: &Path) -> Result<PathBuf, String> {
    let runtime_dir = root.join("runtime");
    let isolated_exe = runtime_dir.join("blender").join("blender.exe");
    if isolated_exe.is_file() {
        return Ok(isolated_exe);
    }

    println!("=============================================================");
    println!("  {APP_NAME} — First-Time Standalone Setup");
    println!("  Install folder: {}", root.display());
    println!("  Runs NATIVELY on Intel HD 4000 / OpenGL 3.3+ (zero Mesa3D!)");
    println!("=============================================================");

    fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("Failed creating runtime dir: {e}"))?;

    if let Some(local_zip) = find_local_asset(exe_dir, root, BLENDER_ZIP_NAME) {
        if verify_sha256(&local_zip, BLENDER_ZIP_SHA256).is_ok() {
            let exe = extract_zip_to_portable(&local_zip, &runtime_dir)?;
            println!("[esplender 3.6] Portable Blender 3.6.23 LTS ready.");
            return Ok(exe);
        }
    }

    let dl_dir = runtime_dir.join("_download");
    let dl_zip = dl_dir.join(BLENDER_ZIP_NAME);
    download_blender_zip(&dl_zip)?;
    if let Err(e) = verify_sha256(&dl_zip, BLENDER_ZIP_SHA256) {
        let _ = fs::remove_file(&dl_zip);
        return Err(e);
    }
    let exe = extract_zip_to_portable(&dl_zip, &runtime_dir)?;
    let _ = fs::remove_dir_all(&dl_dir);
    println!("[esplender 3.6] Portable Blender 3.6.23 LTS ready.");
    Ok(exe)
}

pub fn create_shortcuts(esplender_exe: &Path, icon_exe: &Path, root: &Path) -> Result<(), String> {
    let target = esplender_exe.display().to_string().replace('\'', "''");
    let wd = root.display().to_string().replace('\'', "''");
    let icon = icon_exe.display().to_string().replace('\'', "''");
    let ps = format!(
        r#"$ErrorActionPreference='Stop'; $ws=New-Object -ComObject WScript.Shell; foreach ($folder in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{ $p=Join-Path $folder '{name}.lnk'; $sc=$ws.CreateShortcut($p); $sc.TargetPath='{target}'; $sc.WorkingDirectory='{wd}'; $sc.IconLocation='{icon},0'; $sc.Description='{name} — Native Hardware OpenGL + AI MCP Ready'; $sc.Save() }}"#,
        name = APP_NAME,
        target = target,
        wd = wd,
        icon = icon,
    );
    let st = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("Failed creating shortcuts: {e}"))?;
    if !st.success() {
        return Err("PowerShell shortcut creation failed.".into());
    }
    Ok(())
}

pub fn uninstall_app(root: &Path) -> Result<(), String> {
    let ps = format!(
        r#"foreach ($folder in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{ $p=Join-Path $folder '{name}.lnk'; if (Test-Path -LiteralPath $p) {{ Remove-Item -LiteralPath $p -Force }} }}"#,
        name = APP_NAME,
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    let runtime = root.join("runtime");
    if runtime.exists() {
        fs::remove_dir_all(&runtime).map_err(|e| format!("Failed removing runtime: {e}"))?;
    }
    println!("[esplender 3.6] Uninstalled cleanly. You may also delete: {}", root.display());
    Ok(())
}

pub fn pause_before_exit() {
    print!("Press Enter to close...");
    let _ = io::stdout().flush();
    let mut line = String::new();
    let _ = io::stdin().read_line(&mut line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_certutil_sha256_output() {
        let s = "SHA256 hash:\r\ne3296eba7eab32c2e5182459ec7614af32224eee2bd32c9d0a08ffd751c54f3b\r\nDone\r\n";
        assert_eq!(
            parse_certutil_sha256(s).as_deref(),
            Some("e3296eba7eab32c2e5182459ec7614af32224eee2bd32c9d0a08ffd751c54f3b")
        );
    }

    #[test]
    fn detects_transient_dirs() {
        assert!(is_transient_dir(Path::new(r"C:\HDD\Users\Niloy\Downloads")));
        assert!(!is_transient_dir(Path::new(r"C:\HDD\esplender-3.6")));
    }
}
