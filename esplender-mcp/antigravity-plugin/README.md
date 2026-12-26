# esplender-mcp — Native Antigravity Plugin (Blender 3.6 LTS & 4.2 LTS)

Native Antigravity plugin wrapping **`esplender-mcp`**, a **100% pure Rust (zero-crate)** MCP stdio server that connects directly to **esplender 3.6.23 LTS** & **4.2.23 LTS** (or vanilla Blender 3.6/4.2) over loopback TCP `127.0.0.1:9877`.

## Live UI Status in Blender (`N -> esplender`)
- **Disconnected:** `MCP: Disconnected` + `Start MCP Bridge` button.
- **Listening:** `MCP: Waiting for AI...` + red `Disconnect` button (replaces Start).
- **Connected:** `MCP: Connected` + `127.0.0.1:9877 · <N> ops · <last_op>` + red `Disconnect` button (closes active AI sockets immediately).

## One-Click Install for Antigravity
From `esplender-mcp/antigravity-plugin/`:

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

This copies the plugin into `%USERPROFILE%\.gemini\config\plugins\esplender-mcp\` and sets `mcp_config.json` to your installed `esplender-mcp.exe` path.

## Tools (15)
`blender_ping`, `scene_overview`, `create_primitive`, `transform_object`, `mesh_edit`, `manage_modifier`, `create_pbr_material`, `assign_material`, `inspect_datablock`, `viewport_capture`, `qa_check`, `export_asset`, `file_op`, `exec_python`, `batch`.

## Note on Managing the Server
Because `esplender-mcp` runs as a native plugin, its lifecycle is controlled from the plugin page (`Customizations -> esplender-mcp`): disabling the plugin also stops its MCP tools and rules together.
