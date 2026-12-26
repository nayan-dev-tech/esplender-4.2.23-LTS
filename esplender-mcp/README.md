# esplender-mcp v1.1.0

**100% pure Rust (zero external crates, ~268 KB)** Model Context Protocol (MCP) stdio JSON-RPC 2.0 server for **Blender 3.6 LTS & 4.2 LTS** (and `esplender`), enabling any AI client to model, sculpt/modify, create anti-plastic PBR materials, run QA checks, render multi-angle visual previews, and export assets directly.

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
