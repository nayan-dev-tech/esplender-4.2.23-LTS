# Changelog

## v3.6.23.2 + esplender-mcp v1.2.0 (2026-12-26)

### Performance & Pure Rust Core Architecture
- **`esplender_mcp_core.dll` (`src/core.rs`, 100% pure zero-crate Rust `cdylib`, `~173 KB`):** Moved ALL TCP networking (`TCP_NODELAY`), persistent keep-alive client threads, request queuing, `Condvar` sync, op counter, `last_op`, UI state machine, and instant `Disconnect` shutdown into native Rust outside Python's GIL.
- **Persistent `TCP_NODELAY` keep-alive client (`esplender-mcp.exe`):** Reuses one open connection across tool calls with zero-copy raw JSON forwarding, automatic 1-shot reconnect on disconnect, and a new `esplender-mcp bench` command.
- **True `1 ms` Windows wakeup (`timeBeginPeriod(1)` / `timeEndPeriod(1)` while running) + adaptive `1 ms` active / `5 ms` idle polling:** Drops measured round-trip latency from **`59.30 ms` → `1.38 ms` avg (`0.68 ms` min, `724.1 ops/sec`, `43×` faster!)**. `10×` stdio MCP calls finish in **`31.00 ms` total** (including process spawn).
- **Honest scope note:** Only the thin `bpy` execution shim inside Blender stays Python because Blender 3.6/4.2 exposes `bpy.data`/`bpy.ops` solely via Python (no native Rust plugin ABI).
- **Auto-Upgrade (`OPT_VER = 3`)** in `esplender 3.6.23 LTS`.

## v3.6.23.1 + esplender-mcp v1.1.0 (2026-12-26)

### Added & Improved
- **Native Antigravity Plugin (`esplender-mcp/antigravity-plugin/`):** Gives **Blender 3.6.23 LTS** (and 4.2.23 LTS) the same first-class native plugin experience as `blender-rust-mcp` — ships `plugin.json`, `mcp_config.json`, `rules/AGENTS.md`, `assets/logo.svg`, `README.md`, and 1-click `install.ps1`.
- **Dynamic Live Connection UI in Blender (`N -> esplender` on BOTH 3.6 & 4.2):**
  - Stopped: `MCP: Disconnected` + `Start MCP Bridge`.
  - Listening: `MCP: Waiting for AI...` + red `Disconnect` button *(replaces Start)*.
  - Connected: **`MCP: Connected`** (`icon='CHECKMARK'`) + live `127.0.0.1:9877 · <N> ops · <last_op>` + red `Disconnect` button *(closes active sockets immediately)*.
  - Thread-safe `_ui_dirty` main-thread redraw + automatic idle expiry transition back to `Waiting for AI...` after 60 s.
- **Auto-Upgrade (`OPT_VER = 2`):** Existing `esplender 3.6.23 LTS` installs automatically upgrade to the v1.1.0 bridge & panel on next launch without overwriting user `.blend` scenes.
- **4.2 Panel Parity (`src/optimizer.rs`):** `esplender 4.2.23 LTS` now also renders the dynamic MCP status box safely when `esplender_mcp_bridge.py` is installed.
- Updated `esplender-mcp` version to `1.1.0` (strict JSON Schema `items` on all array properties preserved).

## v3.6.23 + esplender-mcp v1.0.0 (2026-12-26)

### Added (Alongside `esplender 4.2.23 LTS` — Nothing Removed!)
- **`esplender-3.6/` (`esplender 3.6.23 LTS`):** Windowless 100% pure Rust (zero-crate, `422.5 KB`, `WINDOWS_GUI`) standalone launcher, auto-installer (`download.blender.org` official SHA-256 verified), OpenGL 3.3+ detector, Blender 3.6 legacy EEVEE anti-lag optimizer, and `N -> esplender` side panel with MCP Start/Stop controls.
  - Empirically bypassed the Intel HD 4000 (`10.18.10.5161`) `overlay_motion_path_point` GLSL driver crash by auto-routing Ivy Bridge HD 4000 to isolated Mesa3D `D3D12 WARP` (OpenGL 4.6) — measured **5.03 s EEVEE** (`8.8x faster` than stock Blender 4.2 `44.22 s`) and `1.09 s` Workbench while keeping Haswell+/NVIDIA/AMD/Arc on Native Hardware OpenGL.
  - Avoids headless `save_homefile()` corruption in Blender 3.6 by saving only `userpref.blend` and applying empty-scene defaults cleanly via `esplender_brand.py`.
- **`esplender-mcp/` (`esplender-mcp v1.0.0`):** 100% pure Rust (zero-crate, `266.5 KB`) MCP stdio JSON-RPC 2.0 server with custom RFC 8259 JSON parser/serializer + universal Blender 3.6 & 4.2 loopback bridge (`127.0.0.1:9877`). Ships **15 typed AI 3D tools** including anti-plastic PBR material creation (auto 3.6 v1 / 4.2 v2 sockets), multi-angle `viewport_capture`, `qa_check`, `export_asset` (Unity/Unreal/Godot/Web), `exec_python`, and `batch`.
- Added `.github/workflows/ci-3-6.yml` and `.github/workflows/release-3-6.yml`.

## v4.2.23.2 (2026-12-25)

### Changed & Fixed
- **Clean windowless launch (no black CMD window, no lingering launcher process):** compiled with `#![windows_subsystem = "windows"]` so double-clicking `esplender 4.2.23 LTS.exe` opens Blender directly with zero extra console window and exits cleanly (`ABOVE_NORMAL` priority preserved). Temporary setup console appears only during first-time download and closes automatically before Blender opens. Added `--monitor` flag for users who want the optional foreground CPU/RAM terminal monitor.
- **Material-switch `Not Responding` fix:** set `max_shader_compilation_subprocesses = 2` (was `0`, which forced synchronous main-thread shader compilation and froze the UI during Material Preview switches).
- **Heavy-load viewport FPS & RAM fix:**
  - Tuned `llvmpipe` worker threads to physical core count (`4` on 4C/8T CPUs instead of `6`) to stop UI/DWM thread starvation.
  - `ultra` profile now applies viewport-only `gl_texture_limit = CLAMP_512`, `simplify_subdivision = 0` (`render = 4` untouched), `use_volumetric_lights = False`, `use_soft_shadows = False`, `use_edit_mode_smooth_wire = False`, `taa_samples = 2`, and `texture_time_out / vbo_time_out = 30`.
- **Built-in `esplender Anti-Lag` N-panel (`N` → `esplender` tab):** 1-click *Heavy Scene Mode*, *Toggle Hair in Viewport*, *Material Preview (Fast)*, *Restore Hair & Subdiv 1*, inline Simplify controls, and *Free Unused RAM*.
- **Automatic config upgrade (`opt_ver=2`):** existing installs automatically upgrade on next double-click with zero commands.
- Added `CREATE_NO_WINDOW` to background helper calls (`reg.exe`, `certutil.exe`, PowerShell shortcuts) and native Win32 `MessageBoxW` error dialogs on silent launches.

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
