# Troubleshooting Blender 4.2 OpenGL 4.3 Error, Unsupported GPU & Viewport Lag (Windows 10/11)

This guide explains why **Blender 4.2.23 LTS** fails to launch on legacy GPUs (such as **Intel HD Graphics 4000**) and how **esplender 4.2.23 LTS** fixes it safely in user mode.

## Common Errors Fixed

- `A graphics card and driver with support for OpenGL 4.3 or higher is required.`
- `Unsupported Graphics Card or Driver`
- Immediate startup crash / `EXCEPTION_ACCESS_VIOLATION` on legacy Intel HD, old AMD Radeon HD, legacy NVIDIA GT, VMs, or Windows Remote Desktop (RDP)
- Severe 3D Viewport lag, frame drops, or slow EEVEE Next shader compilation on 4 GB – 8 GB RAM PCs

## Root Cause: Why Intel HD 4000 Fails Blender 4.2 Natively

Even when OpenGL 4.3 function entry points are partially exposed or shimmed, empirical testing on `ig7icd64.dll` (Build `10.18.10.5161`) shows:

- `GL_MAX_SHADER_STORAGE_BUFFER_BINDINGS` is **strictly capped at 8** (`N=8` passes, `N=12` fails shader compilation).
- Blender 4.2 **EEVEE Next** requires **more than 8 SSBO bindings**.
- Replacing files inside `C:\Windows\System32` risks breaking Windows, driver updates, or kernel anti-cheat systems (e.g., Riot Vanguard `vgk.sys`).

## How `esplender` Solves It Safely

1. Probes the **real** system OpenGL driver (`LOAD_LIBRARY_SEARCH_SYSTEM32`) for OpenGL version and SSBO bindings.
2. If your GPU supports OpenGL 4.3+ and `>8` SSBO bindings (NVIDIA GTX/RTX, AMD RX, Intel Arc, Haswell+), it launches Blender directly on your native GPU.
3. If not, it downloads official **`pal1000/mesa-dist-win`** into its own isolated `runtime/mesa/` folder (never touching `System32` or Secure Boot) and configures Blender's isolated `runtime/blender/` directory automatically.
4. Applies RAM-scaled viewport, texture limit, shadow pool, cache, and undo tuning (`ultra`, `balanced`, or `quality`).

## Choosing Between `llvmpipe` and `d3d12` WARP (Legacy GPUs)

Measured on **Intel Core i7-3770 (4C/8T · AVX · F16C) · Intel HD Graphics 4000 · 8 GB RAM · Windows 11 Pro · 640×360**:

| Backend | 3D Viewport Solid Orbit | EEVEE Next Render | Best For |
|---|---:|---:|---|
| **`llvmpipe` (default, 6T AVX)** | **24.42 FPS** *(40.95 ms)* | 31.07 s | Modeling, sculpting, everyday viewport responsiveness |
| **`d3d12` (Microsoft WARP)** | 11.78 FPS *(84.87 ms)* | **13.54 s** | Fast EEVEE Next batch renders |

Switch anytime:

```powershell
# Faster EEVEE Next renders
.\esplender.exe --setup --profile ultra --backend d3d12

# Faster 3D Viewport Solid Orbit FPS
.\esplender.exe --setup --profile ultra --backend llvmpipe
```

## Quick Fixes for Common Setup Questions

### Windows SmartScreen says "Windows protected your PC"
Community open-source releases without a paid EV code-signing certificate can trigger SmartScreen. Click **More info → Run anyway** only after verifying the file hash against `SHA256SUMS.txt` on the [Releases page](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases/latest) — or compile from source yourself with `cargo build --release`.

### Offline / Slow First-Time Blender Download
If you already downloaded `blender-4.2.23-windows-x64.zip` separately (SHA-256: `82e791475779a7342424a480bdde9a20b43710da9264c60346125aa16cd910cb`), put it in your `Downloads` folder or beside `esplender-4.2.23-LTS-windows-x64.exe`. `esplender` automatically detects, verifies, and extracts it without downloading again.

### Running on a Modern GPU (NVIDIA / AMD / Intel Arc)
No Mesa3D DLLs are ever used on capable GPUs. `esplender` detects native OpenGL 4.3+ and `>8` SSBOs automatically and tunes Blender for full GPU acceleration + live foreground CPU/RAM monitoring.

### Clean Uninstall
```powershell
.\esplender.exe --uninstall
```
Removes the Desktop and Start Menu shortcuts plus the isolated `runtime/` directory.

---

*Still stuck? Run `.\esplender.exe --probe` and share the output in [Issues](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/issues) or [Discussions](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/discussions).*
