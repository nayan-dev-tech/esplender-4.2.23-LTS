<div align="center">

# esplender 4.2.23 LTS

**A 100% Pure Rust, Zero-Dependency Launcher, Auto OpenGL / DirectX / Mesa3D Engine, Advanced Anti-Lag Viewport Optimizer & Zero-Daemon Live Monitor for Blender 4.2.23 LTS**

[![Build Windows](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/actions/workflows/ci.yml/badge.svg)](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/nayan-dev-tech/esplender-4.2.23-LTS?color=2ea44f&label=Release)](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases)
[![Rust](https://img.shields.io/badge/Rust-100%25%20%7C%200%20Crates-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20x64-0078D6?logo=windows)](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0--or--later-blue.svg)](LICENSE)

Run **Blender 4.2.23 LTS** smoothly on **both modern GPUs and legacy PCs (Intel HD 4000, older laptops, 8 GB RAM, VMs)** — with **4.90× faster 3D Viewport Solid Orbit FPS**, **3.27× faster EEVEE Next renders**, and **zero modifications** to Windows `System32`, Secure Boot, or anti-cheat drivers (e.g., Riot Vanguard).

[Download Release](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases/latest) · [Benchmarks](#-real-world-benchmarks) · [Quick Start](#-quick-start) · [How It Works](#-how-it-works) · [FAQ](#-faq)

</div>

---

## Why esplender?

Starting with Blender 4.0+, Blender requires **OpenGL 4.3+** (and **> 8 SSBO bindings** for Blender 4.2 EEVEE Next). On older GPUs like **Intel HD Graphics 4000**, official Windows drivers stop at OpenGL 4.0 — causing Blender 4.2 to refuse to launch or run sluggishly when manually patched.

**esplender 4.2.23 LTS** solves this cleanly across **every Windows 10/11 device**:

- **100% Pure Rust, Zero External Crates** — compiles into a tiny **~363 KB** native binary with LTO + `strip = true`.
- **Automatic Hardware & Native OpenGL Probe** — directly inspects your real GPU (`LOAD_LIBRARY_SEARCH_SYSTEM32`) for OpenGL version & `GL_MAX_SHADER_STORAGE_BUFFER_BINDINGS`.
  - **Modern GPUs (NVIDIA, AMD, Intel Arc, Haswell+):** uses **Native GPU OpenGL 4.3+** with GPU subdivision & GPU Cycles.
  - **Legacy GPUs / VMs (Intel HD 4000, etc.):** automatically downloads official [`pal1000/mesa-dist-win`](https://github.com/pal1000/mesa-dist-win) MSVC runtime (`opengl32.dll`, `libgallium_wgl.dll`, `dxil.dll`) into an **isolated** folder — zero `System32` changes, **100% anti-cheat safe**.
- **Separate, Isolated App** — own `runtime/config`, `runtime/scripts`, `runtime/datafiles`, and `runtime/cache`. Never overwrites your normal Blender installation or preferences.
- **Zero Background Daemons** — launches Blender at `ABOVE_NORMAL` priority and monitors **CPU%, RAM MB, Peak RAM, System Free RAM%, and session time** live in the foreground console (warns at `>= 88%` RAM to prevent swapping/freezes). Exits cleanly when Blender closes.
- **Built-in Live Benchmark** — `--bench` and `--bench-compare` measure real **3D Viewport Orbit FPS**, Workbench, EEVEE Next, and Cycles CPU + OpenImageDenoise.
- **Nothing Missing from Blender** — Modeling, Sculpting, Rigging, Animation, Geometry Nodes, Grease Pencil, Compositor, Video Sequencer, Scripting, EEVEE Next, Cycles + OIDN, and all add-ons/formats remain **100% intact**.

---

## Real-World Benchmarks

Tested on **Intel Core i7-3770 (4C/8T, AVX, F16C)** · **Intel HD Graphics 4000** · **8 GB RAM** · **Windows 11 Pro**:

| Configuration | 3D Viewport Solid Orbit | Workbench (640×360) | EEVEE Next (640×360) | Cycles CPU + OIDN (16 spp) |
|---|---:|---:|---:|---:|
| Stock Blender 4.2.23 (`D3D12 WARP`) | 4.98 FPS (200.69 ms) | 0.52s | 44.22s | 5.77s |
| `esplender balanced` (`D3D12 WARP`) | 12.20 FPS (82.00 ms) | **0.50s** | 17.33s | 5.53s |
| `esplender ultra` (`D3D12 WARP`) | 11.78 FPS (84.87 ms) | 0.73s | **13.54s** *(3.27× faster)* | 5.50s |
| **`esplender ultra` (`llvmpipe 6T`)** *(default)* | **24.42 FPS (40.95 ms)** *(4.90× faster)* | 1.58s | 31.07s | **5.44s** |

- **3D Viewport Solid Orbit FPS:** `4.98 FPS` → **`24.42 FPS`** (**4.90× faster**)
- **EEVEE Next Render:** `44.22s` → **`13.54s`** (**3.27× faster** with `--backend d3d12`)
- **Total Benchmark Suite:** `65.80s` → **`30.97s`** (**2.12× faster** in `balanced`)

---

## How It Works

```mermaid
flowchart TD
    A["esplender.exe (100% Rust, 363 KB)"] --> B["Probe CPU, AVX/F16C, RAM & Win32 Native OpenGL"]
    B --> C{"Native GL >= 4.3 & >8 SSBOs?"}
    C -->|Yes: NVIDIA / AMD / Arc / Haswell+| D["Native GPU OpenGL 4.3+ (Full HW Speed)"]
    C -->|No: Intel HD 4000 / Legacy / VM| E["Auto-Fetch Official Mesa3D MSVC Runtime"]
    E --> F["llvmpipe (Auto-Tuned Threads) or D3D12 WARP"]
    D --> G["Apply RAM/GPU-Adaptive Profile (ultra / balanced / quality)"]
    F --> G
    G --> H["Launch Isolated Blender 4.2.23 LTS (ABOVE_NORMAL)"]
    H --> I["Live Foreground Monitor (CPU%, RAM, Peak, 88% Warning)"]
    I --> J["Clean Exit — Zero Orphan Processes"]
```

---

## Multi-Device Compatibility Matrix

| Hardware / GPU | Auto-Selected Backend | Subdivision & Cycles |
|---|---|---|
| NVIDIA GTX/RTX, AMD RX, Intel Arc, Intel Haswell+ | **Native GPU OpenGL 4.3+** | GPU Subdivision + GPU Cycles (OptiX/CUDA/HIP/oneAPI) |
| Legacy Intel HD 4000 / older iGPU / VM / RDP | **Mesa3D `llvmpipe` (threads−2 AVX)** | CPU OpenSubdiv + Cycles CPU + OpenImageDenoise; switch to `--backend d3d12` for faster EEVEE Next renders |

---

## Quick Start

### Option 1: Download Pre-Built Binary (Recommended)

1. Install **Blender 4.2.23 LTS** (official installer from blender.org).
2. Download `esplender-4.2.23-LTS-windows-x64.exe` from [**Releases**](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases/latest).
3. Place it in its own folder (e.g., `C:\esplender\`) and run:

```powershell
# Inspect your hardware & OpenGL compatibility
.\esplender-4.2.23-LTS-windows-x64.exe --probe

# First-time isolated setup + Desktop shortcut
.\esplender-4.2.23-LTS-windows-x64.exe --setup --profile ultra --create-shortcut --no-launch

# Launch esplender 4.2.23 LTS (or double-click Desktop shortcut)
.\esplender-4.2.23-LTS-windows-x64.exe
```

### Option 2: Build from Source

Requires [Rust](https://rustup.rs/) (stable MSVC toolchain on Windows 10/11):

```powershell
git clone https://github.com/nayan-dev-tech/esplender-4.2.23-LTS.git
cd esplender-4.2.23-LTS
cargo test --release
cargo build --release
# Output: target\release\esplender.exe
```

---

## CLI Reference

| Command | Description |
|---|---|
| `--probe` | Print CPU, SIMD, RAM, GPU, and native OpenGL / SSBO compatibility report |
| `--setup` | Deploy selected backend (isolated) & regenerate optimized `userpref.blend` / `startup.blend` |
| `--profile ultra\|balanced\|quality` | Choose viewport/render tuning preset (`ultra` max FPS, `balanced` default, `quality` high detail) |
| `--backend auto\|native\|d3d12\|llvmpipe` | Override graphics backend (`d3d12` is fastest for EEVEE Next on legacy GPUs) |
| `--threads <N>` | Override `llvmpipe` thread count (auto-tuned by default to leave OS headroom) |
| `--blender <path>` | Specify a custom `blender.exe` location |
| `--bench` | Run live 3D Viewport Orbit FPS + Workbench + EEVEE Next + Cycles OIDN benchmark |
| `--bench-compare` | Compare stock `--factory-startup` vs tuned `esplender` side by side |
| `--create-shortcut` | Create `esplender 4.2.23 LTS.lnk` on the Windows Desktop |
| `--no-launch` | Perform setup/actions without opening the Blender GUI |

### Common Recipes

```powershell
# Switch to D3D12 WARP for ~3.3× faster EEVEE Next renders on legacy GPUs
.\esplender.exe --setup --profile ultra --backend d3d12

# Switch back to llvmpipe for ~4.9× faster 3D Viewport Solid Orbit FPS
.\esplender.exe --setup --profile ultra --backend llvmpipe

# Open a .blend file directly inside esplender with live monitoring
.\esplender.exe "D:\Projects\scene.blend"
```

---

## FAQ

**Is everything written in Rust?**
Every line of `esplender`'s own application code (`src/*.rs`) is **100% pure Rust with zero external crates**. Blender's own configuration script is embedded Python (because Blender's API is Python), Mesa3D is downloaded via built-in Windows PowerShell + `tar.exe`, and Blender 4.2.23 LTS itself remains the official C/C++/Python engine.

**Is anything missing compared to standard Blender 4.2.23 LTS?**
No. Every Blender feature (Modeling, Sculpting, Geometry Nodes, Rigging, Animation, Grease Pencil, Compositor, Video Sequencer, EEVEE Next, Cycles + OpenImageDenoise, Python API, add-ons, import/export) is **100% preserved**. Optimization profiles only tune viewport/render defaults, which you can switch anytime inside Blender or via `--profile`.

**Is it safe with Windows 11, Secure Boot, and anti-cheat (e.g., Riot Vanguard)?**
Yes. `esplender` operates strictly in user mode inside its own folder. It never modifies `C:\Windows\System32`, never installs kernel drivers, and never changes Secure Boot or test-signing settings.

**Why aren't `blender.exe` or Mesa DLLs inside this Git repo?**
To keep the repository fast, clean, and compliant with GitHub's 100 MB file limit, `runtime/` and binaries are gitignored. Each user's `esplender.exe` automatically discovers their Blender install and downloads official Mesa3D releases only when their GPU requires it.

---

## Contributing & Security

- Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md).
- To report a security issue, see [SECURITY.md](SECURITY.md).
- Release history: [CHANGELOG.md](CHANGELOG.md).

## License

Licensed under **GPL-3.0-or-later** — see [LICENSE](LICENSE).
Blender is a registered trademark of the Blender Foundation. Mesa3D binaries are fetched from [`pal1000/mesa-dist-win`](https://github.com/pal1000/mesa-dist-win).
