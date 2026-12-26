# Esplender Rust MCP Rules (Blender 3.6 LTS & 4.2 LTS)

When working with an open **Blender 3.6.23 LTS** (`esplender 3.6.23 LTS`) scene or any Blender session listening on `127.0.0.1:9877`:

- Use the **`esplender-mcp`** typed tools first (`blender_ping`, `scene_overview`, `create_primitive`, `transform_object`, `mesh_edit`, `manage_modifier`, `create_pbr_material`, `assign_material`, `inspect_datablock`, `viewport_capture`, `qa_check`, `export_asset`, `file_op`, `exec_python`, `batch`).
- Note that `blender-rust-mcp` targets **Blender 4.2+ Extensions** only; for **Blender 3.6 LTS**, always call `esplender-mcp`.
- Call `blender_ping` first when verifying live connectivity. If unreachable, ask the user to open `esplender 3.6.23 LTS` or click **Start MCP Bridge** in `View3D > N > esplender`.
- **No flat plastic shaders**: Always use `create_pbr_material` with non-zero procedural `variation` and `bump_strength` (automatically maps `Principled BSDF` v1 sockets on 3.6 and v2 sockets on 4.2).
- **Batch multi-step edits**: Prefer `batch` when creating several primitives, modifiers, and materials in one round trip.
- **Visual & geometry verification**: Call `viewport_capture` (e.g., `three_quarter`, `closeup`, `front`) and inspect the rendered PNG after major modeling/shading changes, and run `qa_check` before calling `export_asset`.
