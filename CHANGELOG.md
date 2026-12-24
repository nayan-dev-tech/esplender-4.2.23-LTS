# Changelog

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
