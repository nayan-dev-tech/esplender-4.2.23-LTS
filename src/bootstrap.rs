// Zero-hassle portable Blender 4.2.23 LTS bootstrapper & Windows app installer.
// 100% pure Rust (zero external crates). Never touches System32, Program Files,
// Windows Uninstall registry, Secure Boot, or kernel drivers.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::hardware::{HardwareReport, Profile};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const APP_NAME: &str = "esplender 4.2.23 LTS";
pub const APP_DIR_NAME: &str = "esplender-4.2.23-LTS";
pub const INSTALLED_EXE_NAME: &str = "esplender 4.2.23 LTS.exe";

const BLENDER_ZIP_NAME: &str = "blender-4.2.23-windows-x64.zip";
const BLENDER_ZIP_URL: &str =
    "https://download.blender.org/release/Blender4.2/blender-4.2.23-windows-x64.zip";
// Official hash from https://download.blender.org/release/Blender4.2/blender-4.2.23.sha256
const BLENDER_ZIP_SHA256: &str =
    "82e791475779a7342424a480bdde9a20b43710da9264c60346125aa16cd910cb";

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

/// Resolves where `runtime/` lives.
/// - Dev builds (`target/release` or `target/debug`) stay in the repo root.
/// - If `runtime/` already sits next to the exe, stay portable there.
/// - If launched from Downloads/Desktop/Temp, install permanently into `%LOCALAPPDATA%\esplender-4.2.23-LTS`
///   so deleting the downloaded file never breaks shortcuts.
/// - Otherwise (dedicated folder like `C:\esplender\`), stay portable beside the exe.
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

/// Copies the running exe into the permanent install folder when launched from Downloads/Desktop/Temp.
pub fn ensure_installed_exe(current_exe: &Path, install_root: &Path, should_copy: bool) -> PathBuf {
    if !should_copy {
        return current_exe.to_path_buf();
    }
    let dst = install_root.join(INSTALLED_EXE_NAME);
    if same_path(current_exe, &dst) {
        return dst;
    }
    if fs::create_dir_all(install_root).is_ok() {
        // Always update installed binary when launched from a newer downloaded exe.
        if fs::copy(current_exe, &dst).is_ok() {
            return dst;
        }
    }
    current_exe.to_path_buf()
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

pub fn auto_profile_for_hw(hw: &HardwareReport) -> Profile {
    if hw.recommended_backend.is_software() || hw.total_ram_mb <= 10_240 {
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
    // Check redirected Downloads folder (e.g. moved to another drive such as C:\HDD\Users\...\Downloads)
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
                    let raw = line[pos + marker.len()..].trim();
                    let expanded = expand_env_percent(raw);
                    let p = PathBuf::from(expanded);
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
    println!("[esplender] Verifying SHA-256 integrity of {}...", file.display());
    let out = Command::new("certutil.exe")
        .args(["-hashfile", &file.to_string_lossy(), "SHA256"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed running certutil.exe: {e}"))?;
    if !out.status.success() {
        return Err("certutil.exe failed while computing SHA-256.".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let actual = parse_certutil_sha256(&text)
        .ok_or_else(|| "Could not parse SHA-256 output from certutil.exe.".to_string())?;
    if actual != expected_hex.to_ascii_lowercase() {
        return Err(format!(
            "SHA-256 mismatch!\n  expected: {expected_hex}\n  actual  : {actual}"
        ));
    }
    println!("[esplender] SHA-256 verified OK.");
    Ok(())
}

fn download_blender_zip(dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating download dir: {e}"))?;
    }

    println!("[esplender] Downloading official Blender 4.2.23 LTS (~365 MB, one-time setup)...");
    println!("  Source: {BLENDER_ZIP_URL}");
    let curl_status = Command::new("curl.exe")
        .args([
            "-L",
            "--fail",
            "--retry",
            "3",
            "--retry-delay",
            "2",
            "--progress-bar",
            "-C",
            "-",
            "-o",
        ])
        .arg(dst)
        .arg(BLENDER_ZIP_URL)
        .status();

    if let Ok(st) = curl_status {
        if st.success() && dst.is_file() {
            return Ok(());
        }
    }

    println!("[esplender] curl.exe unavailable or failed; falling back to PowerShell download...");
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
        return Err("Failed downloading Blender 4.2.23 LTS from download.blender.org. Check your internet connection.".into());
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
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_blender_exe_recursive(&p, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

fn finalize_staged_blender(stage_dir: &Path, target_dir: &Path) -> Result<PathBuf, String> {
    let found_exe = find_blender_exe_recursive(stage_dir, 0)
        .ok_or_else(|| "blender.exe was not found inside the extracted archive.".to_string())?;
    let src_dir = found_exe
        .parent()
        .ok_or_else(|| "Invalid extracted Blender path.".to_string())?;

    if !src_dir.join("4.2").is_dir() {
        return Err("Extracted archive is missing the Blender 4.2 data directory.".into());
    }

    if target_dir.exists() {
        fs::remove_dir_all(target_dir)
            .map_err(|e| format!("Failed clearing previous runtime\\blender folder: {e}"))?;
    }
    if let Some(parent) = target_dir.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating runtime directory: {e}"))?;
    }

    fs::rename(src_dir, target_dir)
        .map_err(|e| format!("Failed moving Blender runtime into place: {e}"))?;
    let _ = fs::remove_dir_all(stage_dir);

    let final_exe = target_dir.join("blender.exe");
    if !final_exe.is_file() {
        return Err("blender.exe missing after staging move.".into());
    }
    Ok(final_exe)
}

fn extract_zip_to_portable(zip_path: &Path, runtime_dir: &Path) -> Result<PathBuf, String> {
    let stage_dir = runtime_dir.join("_blender_stage");
    let target_dir = runtime_dir.join("blender");
    let _ = fs::remove_dir_all(&stage_dir);
    fs::create_dir_all(&stage_dir).map_err(|e| format!("Failed creating staging dir: {e}"))?;

    println!("[esplender] Extracting Blender 4.2.23 LTS into isolated runtime...");
    let st = Command::new("tar.exe")
        .args(["-xf"])
        .arg(zip_path)
        .args(["-C"])
        .arg(&stage_dir)
        .status()
        .map_err(|e| format!("Failed launching tar.exe: {e}"))?;
    if !st.success() {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err("tar.exe failed extracting Blender portable zip (requires Windows 10/11).".into());
    }

    finalize_staged_blender(&stage_dir, &target_dir)
}

/// Ensures an isolated portable Blender 4.2.23 LTS exists inside `runtime/blender/`.
/// 1. Reuses local `blender-4.2.23-windows-x64.zip` (SHA-256 verified) if already present.
/// 2. Otherwise downloads the official Blender 4.2.23 LTS portable zip (SHA-256 verified) and extracts it.
pub fn ensure_portable_blender(exe_dir: &Path, root: &Path) -> Result<PathBuf, String> {
    let runtime_dir = root.join("runtime");
    let isolated_exe = runtime_dir.join("blender").join("blender.exe");
    if isolated_exe.is_file() {
        return Ok(isolated_exe);
    }

    println!("=============================================================");
    println!("  {APP_NAME} — First-Time Standalone Setup");
    println!("  Install folder: {}", root.display());
    println!("  Zero System32 edits · Zero admin prompt · Zero extra install");
    println!("=============================================================");

    fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("Failed creating runtime directory: {e}"))?;

    if let Some(local_zip) = find_local_asset(exe_dir, root, BLENDER_ZIP_NAME) {
        if verify_sha256(&local_zip, BLENDER_ZIP_SHA256).is_ok() {
            println!("[esplender] Using local archive: {}", local_zip.display());
            let exe = extract_zip_to_portable(&local_zip, &runtime_dir)?;
            println!("[esplender] Portable Blender 4.2.23 LTS ready.");
            return Ok(exe);
        }
        println!("[esplender][NOTE] Ignoring local zip due to checksum mismatch; downloading fresh copy.");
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
    println!("[esplender] Portable Blender 4.2.23 LTS ready.");
    Ok(exe)
}

pub fn create_shortcuts(esplender_exe: &Path, icon_exe: &Path, root: &Path) -> Result<(), String> {
    let target = esplender_exe.display().to_string().replace('\'', "''");
    let wd = root.display().to_string().replace('\'', "''");
    let icon = icon_exe.display().to_string().replace('\'', "''");
    let ps = format!(
        r#"$ErrorActionPreference='Stop'; $ws=New-Object -ComObject WScript.Shell; foreach ($folder in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{ $p=Join-Path $folder '{name}.lnk'; $sc=$ws.CreateShortcut($p); $sc.TargetPath='{target}'; $sc.WorkingDirectory='{wd}'; $sc.IconLocation='{icon},0'; $sc.Description='{name} — Standalone Rust-powered Blender 4.2.23 LTS'; $sc.Save(); Write-Host ('[esplender] Shortcut created: ' + $p) }}"#,
        name = APP_NAME,
        target = target,
        wd = wd,
        icon = icon,
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("Failed creating shortcuts: {e}"))?;
    if !status.success() {
        return Err("PowerShell shortcut creation failed.".into());
    }
    Ok(())
}

pub fn uninstall_app(root: &Path) -> Result<(), String> {
    println!("[esplender] Removing {APP_NAME} shortcuts and runtime files...");
    let ps = format!(
        r#"foreach ($folder in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{ $p=Join-Path $folder '{name}.lnk'; if (Test-Path -LiteralPath $p) {{ Remove-Item -LiteralPath $p -Force; Write-Host ('[esplender] Removed shortcut: ' + $p) }} }}"#,
        name = APP_NAME,
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .status();

    let runtime = root.join("runtime");
    if runtime.exists() {
        fs::remove_dir_all(&runtime)
            .map_err(|e| format!("Failed removing {}: {e}", runtime.display()))?;
        println!("[esplender] Removed: {}", runtime.display());
    }
    println!("[esplender] Uninstall complete. You may also delete: {}", root.display());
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
        let sample = "SHA256 hash of blender.zip:\r\n82e791475779a7342424a480bdde9a20b43710da9264c60346125aa16cd910cb\r\nCertUtil: -hashfile command completed successfully.\r\n";
        assert_eq!(
            parse_certutil_sha256(sample).as_deref(),
            Some("82e791475779a7342424a480bdde9a20b43710da9264c60346125aa16cd910cb")
        );
        let spaced = "SHA256 hash:\n82 e7 91 47 57 79 a7 34 24 24 a4 80 bd de 9a 20 b4 37 10 da 92 64 c6 03 46 12 5a a1 6c d9 10 cb\nDone\n";
        assert_eq!(
            parse_certutil_sha256(spaced).as_deref(),
            Some("82e791475779a7342424a480bdde9a20b43710da9264c60346125aa16cd910cb")
        );
        assert_eq!(parse_certutil_sha256("no hash here"), None);
    }

    #[test]
    fn detects_transient_download_dirs() {
        assert!(is_transient_dir(Path::new(r"C:\Users\Niloy\Downloads")));
        assert!(is_transient_dir(Path::new(r"C:\HDD\Users\Niloy\Downloads")));
        assert!(is_transient_dir(Path::new(r"C:\Users\Niloy\Desktop")));
        assert!(is_transient_dir(Path::new(r"C:\Users\Niloy\AppData\Local\Temp\abc")));
        assert!(!is_transient_dir(Path::new(r"C:\HDD\esplender")));
        assert!(!is_transient_dir(Path::new(r"D:\Apps\esplender-4.2.23-LTS")));
    }

    #[test]
    fn expands_percent_env_vars() {
        env::set_var("ESPLENDER_TEST_DIR", r"C:\TestBase");
        assert_eq!(
            expand_env_percent(r"%ESPLENDER_TEST_DIR%\Downloads"),
            r"C:\TestBase\Downloads"
        );
        env::remove_var("ESPLENDER_TEST_DIR");
    }
}
