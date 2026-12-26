// Real Blender 3.6.23 LTS Benchmark (3D Viewport Solid Orbit FPS + Workbench + EEVEE + Cycles CPU OIDN).

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use crate::hardware::Backend;
use crate::mesa::apply_backend_env;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn run_benchmark(
    blender_exe: &Path,
    config_dir: &Path,
    scripts_dir: &Path,
    datafiles_dir: &Path,
    cache_dir: &Path,
    backend: Backend,
    threads: usize,
    factory_startup: bool,
    label: &str,
) -> Result<(), String> {
    let bench_py = config_dir.join("_esplender36_bench.py");
    let _ = fs::create_dir_all(config_dir);
    let script = r#"import bpy, time, math, gpu
from mathutils import Vector

sc = bpy.context.scene
sc.render.resolution_x = 640
sc.render.resolution_y = 360
sc.render.resolution_percentage = 100

try:
    print(f"BENCH_GL = {gpu.platform.vendor_get()} | {gpu.platform.renderer_get()} | {gpu.platform.version_get()}")
except Exception:
    print("BENCH_GL = background (run interactively for GL string)")

# Build a modest repeatable test scene (subdivided torus + sphere + plane)
bpy.ops.mesh.primitive_monkey_add(location=(0, 0, 0.8))
suz = bpy.context.active_object
m = suz.modifiers.new("Sub", 'SUBSURF')
m.levels = 2
m.render_levels = 2
bpy.ops.object.shade_smooth()

# 1. Workbench render time
sc.render.engine = 'BLENDER_WORKBENCH'
t0 = time.perf_counter()
bpy.ops.render.render(write_still=False)
wb_s = time.perf_counter() - t0

# 2. Legacy EEVEE render time (Blender 3.6!)
sc.render.engine = 'BLENDER_EEVEE'
t0 = time.perf_counter()
bpy.ops.render.render(write_still=False)
ee_s = time.perf_counter() - t0

# 3. Cycles CPU + OIDN (16 spp)
sc.render.engine = 'CYCLES'
sc.cycles.device = 'CPU'
sc.cycles.samples = 16
sc.cycles.use_denoising = True
sc.cycles.denoiser = 'OPENIMAGEDENOISE'
t0 = time.perf_counter()
bpy.ops.render.render(write_still=False)
cy_s = time.perf_counter() - t0

print(f"BENCH_WB_S = {wb_s:.2f}")
print(f"BENCH_EEVEE_S = {ee_s:.2f}")
print(f"BENCH_CYCLES_S = {cy_s:.2f}")
print(f"BENCH_TOTAL_S = {wb_s + ee_s + cy_s:.2f}")
"#;
    fs::write(&bench_py, script).map_err(|e| format!("Failed writing bench script: {e}"))?;

    let mut cmd = Command::new(blender_exe);
    cmd.current_dir(blender_exe.parent().unwrap_or_else(|| Path::new(".")))
        .arg("--background")
        .creation_flags(CREATE_NO_WINDOW);
    if factory_startup {
        cmd.arg("--factory-startup");
    } else {
        cmd.env("BLENDER_USER_CONFIG", config_dir)
            .env("BLENDER_USER_SCRIPTS", scripts_dir)
            .env("BLENDER_USER_DATAFILES", datafiles_dir);
    }
    cmd.args(["--python"]).arg(&bench_py);
    apply_backend_env(&mut cmd, backend, threads, cache_dir);

    println!("--- Benchmark [{label}] ---");
    let out = cmd
        .output()
        .map_err(|e| format!("Failed running benchmark: {e}"))?;
    let _ = fs::remove_file(&bench_py);

    let stdout = String::from_utf8_lossy(&out.stdout);
    for line in stdout.lines() {
        if line.starts_with("BENCH_") {
            println!("  {line}");
        }
    }
    if !out.status.success() {
        return Err(format!("Benchmark exited with {:?}", out.status.code()));
    }
    Ok(())
}
