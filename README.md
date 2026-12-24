<p align="center">
  <a href="https://github.com/nayan-dev-tech/esplender-4.2.23-LTS">
    <img src="assets/banner.svg" alt="esplender 4.2.23 LTS" width="100%"/>
  </a>
</p>

<p align="center">
  <a href="https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases/latest"><img src="https://img.shields.io/github/v/release/nayan-dev-tech/esplender-4.2.23-LTS?style=flat-square&label=release&color=D97736&labelColor=161B22" alt="Release"/></a>
  <a href="https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/actions"><img src="https://img.shields.io/github/actions/workflow/status/nayan-dev-tech/esplender-4.2.23-LTS/ci.yml?branch=main&style=flat-square&label=ci&color=30363D&labelColor=161B22" alt="CI"/></a>
  <img src="https://img.shields.io/badge/rust-std%20only-30363D?style=flat-square&labelColor=161B22" alt="Rust std only"/>
  <img src="https://img.shields.io/badge/platform-windows%20x64-30363D?style=flat-square&labelColor=161B22" alt="Windows x64"/>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/nayan-dev-tech/esplender-4.2.23-LTS?style=flat-square&label=license&color=30363D&labelColor=161B22" alt="License"/></a>
</p>

<p align="center">
  <a href="https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases/latest">Releases</a>
  &nbsp;&middot;&nbsp;
  <a href="#benchmarks">Benchmarks</a>
  &nbsp;&middot;&nbsp;
  <a href="#quick-start">Quick Start</a>
  &nbsp;&middot;&nbsp;
  <a href="#architecture">Architecture</a>
  &nbsp;&middot;&nbsp;
  <a href="#cli-reference">CLI</a>
  &nbsp;&middot;&nbsp;
  <a href="#faq">FAQ</a>
</p>

---

**esplender 4.2.23 LTS** is a zero-dependency Rust launcher, hardware probe, viewport optimizer, and foreground resource monitor for [Blender 4.2.23 LTS](https://www.blender.org/download/lts/4-2/) on Windows 10/11 (x64).

Blender 4.2 requires OpenGL 4.3+ and more than 8 shader storage buffer (SSBO) bindings. Older GPUs such as Intel HD Graphics 4000 fail to launch it natively. `esplender` probes the real system OpenGL driver via `LOAD_LIBRARY_SEARCH_SYSTEM32`, routes modern GPUs directly to native hardware, and provisions an isolated Mesa3D backend (`llvmpipe` or `d3d12` WARP) on legacy systems — without modifying `C:\Windows\System32`, kernel drivers, or Secure Boot.

## Design Goals

| Property | Detail |
|---|---|
| **Zero external crates** | Pure Rust `std` + direct Win32 FFI. Compiles with LTO and `strip = true` to a **363 KB** executable. |
| **Isolated runtime** | Uses its own `config/`, `scripts/`, `datafiles/`, and shader `cache/`. Existing Blender installations stay untouched. |
| **Hardware-adaptive** | Selects native GPU or Mesa3D automatically and scales thread count, cache limits, and undo budgets to host RAM. |
| **OS and anti-cheat safe** | Strictly user-mode. Never edits `System32`, driver signing, Secure Boot, or kernel anti-cheat (e.g., `vgk.sys`). |
| **No background daemon** | Launches Blender at `ABOVE_NORMAL` priority, displays live CPU/RAM metrics in the foreground, and exits when Blender closes. |
| **Full Blender parity** | Modeling, Sculpting, Geometry Nodes, Rigging, EEVEE Next, Cycles + OIDN, Grease Pencil, Compositor, and add-ons remain intact. |

## Benchmarks

<p align="center">
  <img src="assets/benchmarks.svg" alt="esplender 4.2.23 LTS benchmark results" width="100%"/>
</p>

Measured on **Intel Core i7-3770** (4C/8T, AVX, F16C), **Intel HD Graphics 4000**, **8 GB RAM**, **Windows 11 Pro Build 26200**, resolution **640x360**. Reproduce on your own machine with `--bench-compare`.

| Configuration | Viewport Solid Orbit | Workbench | EEVEE Next | Cycles CPU + OIDN (16 spp) | Total Suite |
|---|---:|---:|---:|---:|---:|
| Stock Blender 4.2.23 (`D3D12 WARP`) | 4.98 FPS *(200.69 ms)* | 0.52 s | 44.22 s | 5.77 s | 65.80 s |
| `esplender balanced` (`D3D12 WARP`) | 12.20 FPS *(82.00 ms)* | **0.50 s** | 17.33 s | 5.53 s | 30.97 s |
| `esplender ultra` (`D3D12 WARP`) | 11.78 FPS *(84.87 ms)* | 0.73 s | **13.54 s** *(3.27x)* | 5.50 s | **27.61 s** |
| `esplender ultra` (`llvmpipe 6T`, default) | **24.42 FPS** *(40.95 ms, 4.90x)* | 1.58 s | 31.07 s | **5.44 s** | 48.49 s |

**Why two Mesa3D backends:** Direct `llvmpipe` AVX JIT avoids D3D12 runtime overhead per frame swap (`2x` faster Solid viewport orbit), while Microsoft WARP's DXIL compiler accelerates complex EEVEE Next shaders (`2.3x` faster renders). Default is `llvmpipe` for responsive modeling; switch anytime with `--backend d3d12`.

## Terminal Output

<p align="center">
  <img src="assets/terminal-demo.svg" alt="esplender terminal probe and foreground monitor" width="100%"/>
</p>

## Architecture

<p align="center">
  <img src="assets/architecture.svg" alt="esplender four-stage execution pipeline" width="100%"/>
</p>

| Capability | Stock Blender 4.2.23 | `esplender 4.2.23 LTS` |
|---|:---:|:---:|
| Launches on legacy GPUs (e.g., Intel HD 4000) | No | Yes (auto Mesa3D) |
| Native OpenGL 4.3+ on modern GPUs | Yes | Yes (auto-detected) |
| Viewport and memory tuned to host RAM | Manual | Automatic (`ultra` / `balanced` / `quality`) |
| Foreground CPU, RAM, and 88% freeze warning | No | Yes (zero daemons) |
| Integrated orbit FPS & render benchmark | No | Yes (`--bench`, `--bench-compare`) |
| Existing Blender preferences unaffected | N/A | Yes (isolated runtime) |

## Quick Start

### Pre-built binary

1. Install official **Blender 4.2.23 LTS** from [blender.org](https://www.blender.org/download/lts/4-2/).
2. Download `esplender-4.2.23-LTS-windows-x64.exe` and `SHA256SUMS.txt` from [Releases](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases/latest).
3. Place the executable in a dedicated directory (for example `C:\esplender\`) and run:

```powershell
# Inspect CPU, RAM, GPU, and native OpenGL / SSBO support
.\esplender-4.2.23-LTS-windows-x64.exe --probe

# Deploy isolated backend, apply profile, and create a Desktop shortcut
.\esplender-4.2.23-LTS-windows-x64.exe --setup --profile ultra --create-shortcut --no-launch

# Launch Blender through esplender with live foreground monitoring
.\esplender-4.2.23-LTS-windows-x64.exe
```

### Build from source

Requires the stable Rust toolchain (`rustc` / `cargo`, MSVC target on Windows).

```powershell
git clone https://github.com/nayan-dev-tech/esplender-4.2.23-LTS.git
cd esplender-4.2.23-LTS
cargo test --release
cargo build --release
# Output: target\release\esplender.exe (~363 KB)
```

## Profiles

| Profile | Viewport Tex Limit | AA / Aniso / Outline / Cavity | EEVEE Next TAA (VP / Render) | Shadow Pool | Cache / Undo | Target Hardware |
|---|---:|---|---|---:|---|---|
| `ultra` | `1024` | Off / Off / Off / Off (MatCap) | `4` / `8` (no RT) | `64 MB` | `8%` / `4%` (24 steps) | Intel HD 4000, 8 GB RAM, max FPS |
| `balanced` | `2048` (SW) / Off (HW) | Adaptive | `8` / `16` (SW), `16` / `32` (HW) | `128-256 MB` | `12%` / `6%` (32 steps) | Everyday modeling and rendering |
| `quality` | `4096` (SW) / Off (HW) | FXAA / 8x MSAA (HW) | `16` / `32` (SW), `32` / `64` (HW) | `256-512 MB` | `20%` / `10%` (48 steps) | Modern discrete GPUs |

## Device Compatibility

| Hardware Class | Selected Backend | Subdivision & Cycles |
|---|---|---|
| NVIDIA GTX/RTX, AMD RX, Intel Arc, Haswell+ (`GL >= 4.3`, `>8 SSBOs`) | Native GPU OpenGL 4.3+ | GPU Subdivision + GPU Cycles (OptiX / CUDA / HIP / oneAPI) |
| Intel HD 4000, legacy iGPUs, VMs, RDP (`GL < 4.3` or `<=8 SSBOs`) | Mesa3D `llvmpipe` (`threads - 2`, AVX) | CPU OpenSubdiv + Cycles CPU + OIDN (optional `--backend d3d12`) |

## CLI Reference

| Flag | Purpose |
|---|---|
| `--probe` | Print CPU, SIMD, RAM, GPU, and native OpenGL / SSBO compatibility report |
| `--setup` | Deploy backend into isolated `runtime/` and write tuned `userpref.blend` / `startup.blend` |
| `--profile ultra\|balanced\|quality` | Select viewport and render tuning profile |
| `--backend auto\|native\|d3d12\|llvmpipe` | Override automatic graphics backend detection |
| `--threads <N>` | Override `llvmpipe` worker thread count |
| `--blender <path>` | Specify a custom `blender.exe` location |
| `--bench` | Run Viewport Solid Orbit FPS, Workbench, EEVEE Next, and Cycles OIDN benchmark |
| `--bench-compare` | Compare stock `--factory-startup` against the active `esplender` configuration |
| `--create-shortcut` | Create `esplender 4.2.23 LTS.lnk` on the Windows Desktop |
| `--no-launch` | Complete setup without starting the Blender GUI |

```powershell
# Switch to D3D12 WARP (~3.3x faster EEVEE Next renders on legacy GPUs)
.\esplender.exe --setup --profile ultra --backend d3d12

# Switch back to llvmpipe (~4.9x faster Solid viewport orbit)
.\esplender.exe --setup --profile ultra --backend llvmpipe

# Launch a specific project file with live foreground monitoring
.\esplender.exe "D:\Projects\scene.blend"
```

## FAQ

**Is the entire application written in Rust?**
All `esplender` application logic (`src/*.rs`) is pure Rust with zero external crates. The embedded preference-tuning script runs inside Blender as Python (required by Blender's API), archive extraction/shortcuts invoke built-in Windows PowerShell and `tar.exe`, and Blender 4.2.23 LTS itself remains the upstream C/C++/Python engine.

**Are any Blender features removed?**
No. Profiles only adjust viewport, shading, cache, and render defaults, all of which remain editable inside Blender or via `--profile`.

**Why are Blender and Mesa3D binaries excluded from the repository?**
`runtime/` and compiled artifacts are gitignored to keep the repository small and clean. `esplender` locates your installed Blender binary and fetches official Mesa3D builds from [`pal1000/mesa-dist-win`](https://github.com/pal1000/mesa-dist-win) only when the host GPU requires a fallback.

**Is it safe with Windows 11, Secure Boot, and Riot Vanguard?**
Yes. All files stay inside the application directory in user mode. No system files, drivers, or boot settings are modified.

## Project Documentation

- [CONTRIBUTING.md](CONTRIBUTING.md) — contribution guidelines
- [SECURITY.md](SECURITY.md) — security reporting policy
- [CHANGELOG.md](CHANGELOG.md) — release notes
- [LICENSE](LICENSE) — GNU General Public License v3.0 or later

<sub>Blender is a registered trademark of the Blender Foundation. Mesa3D binaries are sourced directly from <code>pal1000/mesa-dist-win</code>.</sub>
