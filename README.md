<div align="center">

<a href="https://github.com/nayan-dev-tech/esplender-4.2.23-LTS">
  <img src="assets/banner.svg" alt="esplender 4.2.23 LTS Banner" width="100%"/>
</a>

<br/><br/>

[![Release](https://img.shields.io/github/v/release/nayan-dev-tech/esplender-4.2.23-LTS?style=for-the-badge&color=F5792A&labelColor=161B22&logo=github)](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/nayan-dev-tech/esplender-4.2.23-LTS/ci.yml?branch=main&style=for-the-badge&label=BUILD&color=22C55E&labelColor=161B22)](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/actions)
[![Rust](https://img.shields.io/badge/RUST-100%25%20%C2%B7%200%20CRATES-FB923C?style=for-the-badge&labelColor=161B22&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/WINDOWS-10%20%7C%2011%20x64-38BDF8?style=for-the-badge&labelColor=161B22&logo=windows&logoColor=white)](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases/latest)
[![License](https://img.shields.io/github/license/nayan-dev-tech/esplender-4.2.23-LTS?style=for-the-badge&color=A78BFA&labelColor=161B22)](LICENSE)
[![Stars](https://img.shields.io/github/stars/nayan-dev-tech/esplender-4.2.23-LTS?style=for-the-badge&color=FACC15&labelColor=161B22)](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/stargazers)

<h3>
  <a href="https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases/latest"><strong>⬇ Download Release</strong></a>
  &nbsp;&nbsp;•&nbsp;&nbsp;
  <a href="#-benchmarks">Benchmarks</a>
  &nbsp;&nbsp;•&nbsp;&nbsp;
  <a href="#-quick-start">Quick Start</a>
  &nbsp;&nbsp;•&nbsp;&nbsp;
  <a href="#-how-it-works">Architecture</a>
  &nbsp;&nbsp;•&nbsp;&nbsp;
  <a href="#-faq">FAQ</a>
</h3>

<p>
  <strong>Blender 4.2.23 LTS requires OpenGL 4.3+ and &gt;8 SSBO bindings.</strong><br/>
  <code>esplender</code> detects your hardware automatically and runs Blender smoothly on <em>both</em> modern GPUs and legacy PCs (like Intel HD 4000) — with zero Windows <code>System32</code> edits and zero background daemons.
</p>

</div>

---

## ✨ Highlights

<table>
  <tr>
    <td width="33%" valign="top">
      <h4>🦀 100% Pure Rust, Zero Crates</h4>
      Compiles straight from <code>std</code> + direct Win32 FFI into a <strong>363 KB</strong> native binary with LTO &amp; <code>strip = true</code>. No dependency bloat, no supply-chain noise.
    </td>
    <td width="33%" valign="top">
      <h4>🚀 4.90× Faster Viewport Orbit</h4>
      Empirically tuned across real Blender 4.2 renders: jumps Solid Orbit from <strong>4.98 FPS → 24.42 FPS</strong> on Intel HD 4000 + i7-3770, and EEVEE Next from <strong>44.22 s → 13.54 s</strong>.
    </td>
    <td width="33%" valign="top">
      <h4>🧠 Smart Auto-Detection</h4>
      Probes the real system OpenGL driver (<code>LOAD_LIBRARY_SEARCH_SYSTEM32</code>). Modern GPUs use native hardware; legacy GPUs auto-fetch official Mesa3D.
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <h4>🛡️ Anti-Cheat &amp; OS Safe</h4>
      Strictly user-mode inside its own folder. Never touches <code>C:\Windows\System32</code>, kernel drivers, Secure Boot, or Riot Vanguard (<code>vgk.sys</code>).
    </td>
    <td width="33%" valign="top">
      <h4>📦 Fully Isolated Separate App</h4>
      Own <code>config/</code>, <code>scripts/</code>, <code>datafiles/</code>, and shader <code>cache/</code>. Your standard Blender 4.2 install and preferences stay completely untouched.
    </td>
    <td width="33%" valign="top">
      <h4>📊 Zero-Daemon Live Monitor</h4>
      Launches Blender at <code>ABOVE_NORMAL</code> priority, tracks live CPU%, RAM, Peak RAM &amp; alerts at <strong>≥88%</strong> system RAM. Exits cleanly the instant Blender closes.
    </td>
  </tr>
</table>

---

## 📊 Benchmarks

<p align="center">
  <img src="assets/benchmarks.svg" alt="esplender 4.2.23 LTS Real-World Benchmarks" width="100%"/>
</p>

<details>
<summary><strong>View full raw benchmark table (reproducible via <code>--bench-compare</code>)</strong></summary>

<br/>

Tested on **Intel Core i7-3770** (4C/8T · AVX · F16C) · **Intel HD Graphics 4000** · **8 GB RAM** · **Windows 11 Pro Build 26200** · Resolution **640×360**:

| Configuration | 3D Viewport Solid Orbit | Workbench | EEVEE Next | Cycles CPU + OIDN (16 spp) | Total Suite |
|---|---:|---:|---:|---:|---:|
| Stock Blender 4.2.23 (`D3D12 WARP`) | 4.98 FPS *(200.69 ms)* | 0.52 s | 44.22 s | 5.77 s | 65.80 s |
| `esplender balanced` (`D3D12 WARP`) | 12.20 FPS *(82.00 ms)* | **0.50 s** | 17.33 s | 5.53 s | **30.97 s** |
| `esplender ultra` (`D3D12 WARP`) | 11.78 FPS *(84.87 ms)* | 0.73 s | **13.54 s** *(3.27×)* | 5.50 s | **27.61 s** |
| **`esplender ultra` (`llvmpipe 6T`)** ★ | **24.42 FPS *(40.95 ms)*** *(4.90×)* | 1.58 s | 31.07 s | **5.44 s** | 48.49 s |

> **Why two Mesa backends?** Direct LLVMpipe AVX JIT eliminates D3D12 runtime overhead per frame swap (**2× faster Solid viewport orbit**), while Microsoft's WARP DXIL compiler accelerates heavy **EEVEE Next** shaders (**2.3× faster renders**). Default is `llvmpipe` for smooth modeling; switch anytime with `--backend d3d12`.

</details>

---

## 🖥️ Live Terminal Preview

<p align="center">
  <img src="assets/terminal-demo.svg" alt="esplender 4.2.23 LTS Live Foreground Monitor" width="100%"/>
</p>

---

## 🔧 How It Works

<p align="center">
  <img src="assets/architecture.svg" alt="esplender 4.2.23 LTS Architecture Pipeline" width="100%"/>
</p>

### Stock Blender vs `esplender 4.2.23 LTS`

| Capability | Stock Blender 4.2.23 LTS | `esplender 4.2.23 LTS` |
|---|:---:|:---:|
| Runs on legacy GPUs (e.g., Intel HD 4000) | ❌ Refuses to launch | ✅ Auto Mesa3D setup |
| Full speed on modern NVIDIA / AMD / Arc GPUs | ✅ | ✅ Native GL 4.3+ auto-detected |
| 3D Viewport & memory auto-tuned to host RAM | ❌ | ✅ Dynamic `ultra` / `balanced` / `quality` |
| Real-time CPU / RAM / freeze-prevention alert | ❌ | ✅ Foreground live monitor (0 daemons) |
| Built-in Viewport Orbit FPS benchmark | ❌ | ✅ `--bench` & `--bench-compare` |
| Standard Blender config & features preserved | — | ✅ 100% isolated, zero missing features |

---

## 🚀 Quick Start

### 1. One-Click Standalone App *(Recommended — No Separate Blender Install!)*

1. Download **`esplender-4.2.23-LTS-windows-x64.exe`** from [**Releases**](https://github.com/nayan-dev-tech/esplender-4.2.23-LTS/releases/latest) *(SHA-256 verified via `SHA256SUMS.txt`)*.
2. **Double-click it!** That's it — zero PowerShell commands, zero admin prompt, zero separate Blender install needed.

On first launch, `esplender` automatically:
- Installs itself cleanly into `%LOCALAPPDATA%\esplender-4.2.23-LTS\` *(or stays portable if placed in a custom folder like `C:\esplender\`)*
- Downloads the official **Blender 4.2.23 LTS** portable archive *(~365 MB, one-time, SHA-256 verified)* straight into its isolated `runtime\` folder
- Probes your GPU/OpenGL/SSBO support and fetches official **Mesa3D** automatically if your GPU needs it
- Picks the optimal profile (`ultra` for legacy/≤10 GB RAM PCs, `balanced` otherwise)
- Creates **Desktop** & **Start Menu** shortcuts (`esplender 4.2.23 LTS`) and opens straight into Blender!

Every launch after that starts directly in under 1 second. To remove everything cleanly anytime, run:

```powershell
.\esplender-4.2.23-LTS-windows-x64.exe --uninstall
```

### 2. Build from Source

```powershell
git clone https://github.com/nayan-dev-tech/esplender-4.2.23-LTS.git
cd esplender-4.2.23-LTS
cargo test --release
cargo build --release
# Output: target\release\esplender.exe (~363 KB)
```

---

## 🎛️ Optimization Profiles

| Profile | Viewport Tex Limit | AA / Aniso / Outline / Cavity | EEVEE Next TAA (VP / Render) | Shadow Pool | Memory Cache / Undo | Best For |
|---|---:|---|---|---:|---|---|
| **`ultra`** | `1024` | Off / Off / Off / Off *(MatCap)* | `4` / `8` *(no RT)* | `64 MB` | `8%` / `4%` *(24 steps)* | Intel HD 4000, 8 GB RAM, max FPS |
| **`balanced`** | `2048` *(SW)* / Off *(HW)* | Smart per GPU | `8` / `16` *(SW)* · `16` / `32` *(HW)* | `128–256 MB` | `12%` / `6%` *(32 steps)* | Everyday modeling + clean renders |
| **`quality`** | `4096` *(SW)* / Off *(HW)* | FXAA / 8× MSAA *(HW)* | `16` / `32` *(SW)* · `32` / `64` *(HW)* | `256–512 MB` | `20%` / `10%` *(48 steps)* | Modern discrete GPUs |

---

## 🌍 Multi-Device Support Matrix

| Device / GPU Class | Auto-Selected Backend | Subdivision & Cycles |
|---|---|---|
| **NVIDIA GTX/RTX · AMD RX · Intel Arc · Haswell+** *(GL ≥ 4.3, >8 SSBOs)* | **Native GPU OpenGL 4.3+** | GPU Subdivision + GPU Cycles (OptiX/CUDA/HIP/oneAPI) |
| **Intel HD 4000 · Legacy iGPUs · VMs · RDP** *(GL < 4.3 or ≤8 SSBOs)* | **Mesa3D `llvmpipe`** *(threads−2 AVX)* | CPU OpenSubdiv + Cycles CPU + OIDN · Optional `--backend d3d12` for faster EEVEE Next |

---

## 📖 CLI Reference & Common Recipes

<details>
<summary><strong>Click to expand full CLI flags & examples</strong></summary>

<br/>

| Flag | Description |
|---|---|
| `--probe` | Print CPU, SIMD, RAM, GPU, and native OpenGL / SSBO compatibility report |
| `--setup` | Deploy selected backend (isolated) & save optimized `userpref.blend` / `startup.blend` |
| `--profile ultra\|balanced\|quality` | Select viewport & render tuning profile |
| `--backend auto\|native\|d3d12\|llvmpipe` | Force a specific graphics backend |
| `--threads <N>` | Override `llvmpipe` thread count (auto-tuned by default) |
| `--blender <path>` | Point to a custom `blender.exe` installation |
| `--bench` | Run live 3D Viewport Orbit FPS + Workbench + EEVEE Next + Cycles OIDN benchmark |
| `--bench-compare` | Side-by-side stock `--factory-startup` vs tuned `esplender` benchmark |
| `--create-shortcut` | Create `esplender 4.2.23 LTS.lnk` on Desktop & Start Menu |
| `--no-shortcut` | Skip automatic shortcut creation on first run |
| `--no-launch` | Run setup/actions without launching Blender GUI |
| `--uninstall` | Remove shortcuts and isolated `runtime/` files cleanly |

```powershell
# Switch to D3D12 WARP (~3.3× faster EEVEE Next renders on legacy GPUs)
.\esplender.exe --setup --profile ultra --backend d3d12

# Switch back to llvmpipe (~4.9× faster Solid viewport orbit FPS)
.\esplender.exe --setup --profile ultra --backend llvmpipe

# Open a .blend project directly with live foreground monitoring
.\esplender.exe "D:\Projects\scene.blend"
```

</details>

---

## ❓ FAQ

<details>
<summary><strong>Is everything written in Rust?</strong></summary>
<p>Every line of <code>esplender</code>'s own application code (<code>src/*.rs</code>) is <strong>100% pure Rust with zero external crates</strong>. Blender's settings script is embedded Python (because Blender's API is Python), Mesa3D downloads use built-in Windows PowerShell + <code>tar.exe</code>, and Blender 4.2.23 LTS itself remains the official C/C++/Python engine.</p>
</details>

<details>
<summary><strong>Is anything missing compared to standard Blender 4.2.23 LTS?</strong></summary>
<p><strong>No.</strong> Modeling, Sculpting, Geometry Nodes, Rigging, Animation, Grease Pencil, Compositor, Video Sequencer, Scripting, EEVEE Next, Cycles + OpenImageDenoise, and all add-ons/formats remain 100% intact. Profiles only adjust viewport/render defaults, which you can change anytime inside Blender or via <code>--profile</code>.</p>
</details>

<details>
<summary><strong>Is it safe with Windows 11, Secure Boot, and Riot Vanguard?</strong></summary>
<p><strong>Yes.</strong> Strictly user-mode inside its own folder. Zero <code>System32</code> edits, zero kernel drivers, zero Secure Boot or test-signing changes.</p>
</details>

<details>
<summary><strong>Why aren't <code>blender.exe</code> or Mesa DLLs inside this Git repository?</strong></summary>
<p>To keep the repository fast, lightweight, and within GitHub's 100 MB file limit, <code>runtime/</code> and compiled binaries are excluded via <code>.gitignore</code>. On first launch, <code>esplender-4.2.23-LTS-windows-x64.exe</code> automatically downloads official SHA-256-verified Blender 4.2.23 LTS (and Mesa3D only when your GPU needs it) into its own isolated folder — zero manual install required.</p>
</details>

---

## 🤝 Contributing, Security & License

- Contributions welcome → [CONTRIBUTING.md](CONTRIBUTING.md)
- Security policy → [SECURITY.md](SECURITY.md)
- Release history → [CHANGELOG.md](CHANGELOG.md)
- License → **GNU GPL v3.0 or later** ([LICENSE](LICENSE))

*Blender is a registered trademark of the Blender Foundation. Mesa3D binaries are fetched directly from [`pal1000/mesa-dist-win`](https://github.com/pal1000/mesa-dist-win).*

<br/>

<div align="center">
  <strong>If <code>esplender</code> made Blender smooth on your PC, consider giving it a ⭐ on GitHub!</strong>
</div>
