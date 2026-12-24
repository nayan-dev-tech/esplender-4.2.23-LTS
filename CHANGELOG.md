# Changelog

## v4.2.23.1 (2026-12-24)

### Added
- **Zero-hassle standalone first-run setup (`src/bootstrap.rs`, 100% pure Rust, zero crates):** double-clicking `esplender-4.2.23-LTS-windows-x64.exe` now works with **no separate Blender install** required.
- Automatically installs to `%LOCALAPPDATA%\esplender-4.2.23-LTS\` when launched from `Downloads`/`Desktop`/`Temp` (stays portable in dedicated folders).
- Automatically downloads official **Blender 4.2.23 LTS** portable `.zip` (~365 MB, one-time, resume-capable via `curl.exe` with PowerShell fallback) and verifies its official SHA-256 checksum (`82e79147...910cb`) before extracting into isolated `runtime/blender/`.
- Automatically selects `ultra` profile on software-rendered or ≤10 GB RAM PCs (`balanced` otherwise).
- Automatically creates both **Desktop** and **Start Menu** shortcuts on first run (`--no-shortcut` to skip).
- Added `--uninstall` flag for clean removal of shortcuts and `runtime/`, and interactive pause on fatal errors during double-click launches.

## v4.2.23 (2026-12-24)

### Added
- Initial public release of **esplender 4.2.23 LTS** (100% pure Rust, zero external crates, ~363 KB binary).
- Direct Win32 OpenGL probe (`LOAD_LIBRARY_SEARCH_SYSTEM32`) checking OpenGL version and `GL_MAX_SHADER_STORAGE_BUFFER_BINDINGS`.
- Automatic hardware detection (CPU, AVX/AVX2/F16C, RAM, GPU registry info) and dynamic memory/thread budgets.
- On-demand official `pal1000/mesa-dist-win` MSVC runtime setup for legacy GPUs without native OpenGL 4.3+ / >8 SSBOs.
- Completely isolated app runtime (`config`, `scripts`, `datafiles`, `cache`) leaving standard Blender untouched.
- 3 anti-lag optimization profiles: `ultra`, `balanced`, and `quality`.
- Zero-background-daemon live foreground monitor (`ABOVE_NORMAL` priority, CPU%, RAM MB, Peak RAM, SysRAM %, 88% memory warning).
- Built-in live benchmark (`--bench`, `--bench-compare`) measuring 3D Viewport Solid Orbit FPS, Workbench, EEVEE Next, and Cycles CPU + OIDN.
- Automatic Desktop shortcut creator (`--create-shortcut`).
- GitHub Actions CI & automated Release workflows.
