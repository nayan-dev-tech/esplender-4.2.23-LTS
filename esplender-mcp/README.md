# esplender-mcp v1.2.0

**100% pure Rust (zero external crates)** MCP stdio JSON-RPC 2.0 server (`esplender-mcp.exe`, `~297 KB`) **+ native Rust bridge core DLL (`esplender_mcp_core.dll`, `~173 KB`)** for **Blender 3.6 LTS & 4.2 LTS** (and `esplender`).

## Blazing Speed (Real Measured Benchmarks)
- **Before (`v1.1.0`, Python TCP/queue + 50 ms timer):** `59.30 ms` avg (`~16.9 ops/sec`)
- **After (`v1.2.0`, `esplender_mcp_core.dll` + `TCP_NODELAY` keep-alive + `1 ms` adaptive timer + `timeBeginPeriod(1)`):**
  - **`1.38 ms` avg** (`0.68 ms` min, `2.25 ms` max) — **`724.1 ops/sec` (`43×` faster!)**
  - `10×` stdio MCP calls: **`31.00 ms` total** (including launching `esplender-mcp.exe`).

## Architecture
- **100% Pure Rust (`esplender-mcp.exe` + `esplender_mcp_core.dll`):** MCP JSON-RPC, persistent `TCP_NODELAY` keep-alive socket, framing, request queue, `Condvar` sync, op counter, `last_op`, UI state machine, and instant `Disconnect` shutdown.
- **Thin `bpy` shim (`esplender_mcp_bridge.py`):** Blender 3.6/4.2 exposes `bpy.data`/`bpy.ops` solely via Python (no native Rust plugin ABI), so Blender calls into `esplender_mcp_core.dll` via `ctypes` and dispatches only the `bpy` ops on the main thread.

## Native Antigravity Plugin (Same Experience as `blender-rust-mcp`!)
Install with one command:
```powershell
powershell -ExecutionPolicy Bypass -File .\antigravity-plugin\install.ps1
```
Ships `plugin.json`, `mcp_config.json`, `rules/AGENTS.md`, `assets/logo.svg`, and `README.md`.

## Live Connection UI in Blender (`N -> esplender`)
- **Stopped:** `MCP: Disconnected` + `Start MCP Bridge` button.
- **Listening:** `MCP: Waiting for AI...` + red `Disconnect` button *(replaces Start)*.
- **Connected:** `MCP: Connected` (`CHECKMARK`) + `127.0.0.1:9877 · <N> ops · <last_op>` + red `Disconnect` button *(immediately drops active AI sockets)*.

## Manual Setup (Claude Desktop / Cursor / Windsurf / Cline)
```powershell
# Optional: install bridge manually into any Blender startup folder
.\esplender-mcp.exe install --dir "C:\path\to\scripts\startup"

# Verify live connection
.\esplender-mcp.exe ping
```

`esplender 3.6.23 LTS` automatically installs and starts the bridge on `127.0.0.1:9877` (loopback only, never exposed on LAN).

## Tools (15)
`blender_ping`, `scene_overview`, `create_primitive`, `transform_object`, `mesh_edit`, `manage_modifier`, `create_pbr_material`, `assign_material`, `inspect_datablock`, `viewport_capture`, `qa_check`, `export_asset`, `file_op`, `exec_python`, `batch`.

## Build
```powershell
cargo test --release
cargo build --release
```
