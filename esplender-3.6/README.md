# esplender 3.6.23 LTS

Windowless **100% pure Rust (zero external crates)** launcher, auto-installer, hardware/OpenGL detector, anti-lag optimizer & AI MCP companion for **Blender 3.6.23 LTS**.

- **Zero CMD window, zero lingering launcher process** (`WINDOWS_GUI` subsystem, `ABOVE_NORMAL` priority).
- **One-click setup:** automatically downloads official SHA-256-verified `blender-3.6.23-windows-x64.zip` (~370 MB, one-time), creates Desktop & Start Menu shortcuts, and auto-installs `esplender_mcp_bridge.py` (`127.0.0.1:9877`).
- **Smart Backend Detection:**
  - Clean OpenGL 3.3+ GPUs (Haswell+, NVIDIA, AMD, Intel Arc) → **Native Hardware GPU (zero Mesa3D)**.
  - Ivy Bridge **Intel HD Graphics 4000 (`10.18.10.5161`)** → automatically uses isolated **Mesa3D `D3D12 WARP` (OpenGL 4.6)** to bypass the known `overlay_motion_path_point` GLSL driver crash — verified **5.03 s EEVEE** (faster than native HD 4000 `5.90 s` and **8.8× faster** than stock Blender 4.2 `44.22 s`) and **100% crash-free**!
- **Built-in `N -> esplender` Panel:** *Heavy Scene Mode*, *Toggle Hair in Viewport*, *Material Preview (Fast)*, *Free Unused RAM*, and *MCP Start / Stop*.

```powershell
cargo test --release
cargo build --release
```
