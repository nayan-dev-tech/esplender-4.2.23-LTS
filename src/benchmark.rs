// Real live Blender 4.2.23 LTS viewport orbit FPS & render benchmark.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use crate::hardware::Backend;
use crate::mesa::apply_backend_env;

const BENCH_PY: &str = r#"import bpy, gpu, time, os, traceback

LOG = os.environ["ESPLENDER_BENCH_LOG"]
def log(m):
    with open(LOG, "a", encoding="utf-8") as f:
        f.write(m + "\n")
    print(m, flush=True)

def run_bench():
    try:
        log(f"Backend  : {gpu.platform.renderer_get()} | {gpu.platform.version_get()}")
        scene = bpy.context.scene

        # Add a modest test scene (subdivided torus + sphere + default cube)
        bpy.ops.mesh.primitive_torus_add(location=(2.8, 0.0, 0.5), major_segments=48, minor_segments=16)
        bpy.ops.mesh.primitive_uv_sphere_add(location=(-2.6, 0.5, 0.7), segments=32, ring_count=16)

        # 1. Real 3D Viewport Solid Orbit Redraw FPS
        win = bpy.context.window
        area = next((a for a in win.screen.areas if a.type == 'VIEW_3D'), None)
        if area:
            region = next((r for r in area.regions if r.type == 'WINDOW'), None)
            space = area.spaces.active
            if region and space:
                rv3d = space.region_3d
                # Warmup
                with bpy.context.temp_override(window=win, area=area, region=region):
                    for _ in range(5):
                        bpy.ops.wm.redraw_timer(type='DRAW_WIN_SWAP', iterations=1)
                    import mathutils
                    frames = 40
                    t0 = time.perf_counter()
                    for i in range(frames):
                        rv3d.view_rotation = mathutils.Euler((1.1, 0.0, i * 0.15)).to_quaternion()
                        bpy.ops.wm.redraw_timer(type='DRAW_WIN_SWAP', iterations=1)
                    dt = time.perf_counter() - t0
                    fps = frames / dt if dt > 0 else 0.0
                    log(f"VP_SOLID : {fps:.2f} FPS ({(dt/frames)*1000.0:.2f} ms/frame over {frames} frames)")

        # 2. Workbench render (640x360)
        scene.render.resolution_x = 640
        scene.render.resolution_y = 360
        scene.render.resolution_percentage = 100
        scene.render.image_settings.file_format = 'PNG'
        scene.render.engine = 'BLENDER_WORKBENCH'
        scene.render.filepath = os.path.join(os.path.dirname(LOG), "_bench_wb.png")
        t0 = time.perf_counter()
        bpy.ops.render.render(write_still=True)
        log(f"WORKBENCH: {time.perf_counter()-t0:.2f}s")

        # 3. EEVEE Next render (640x360)
        scene.render.engine = 'BLENDER_EEVEE_NEXT'
        scene.render.filepath = os.path.join(os.path.dirname(LOG), "_bench_eevee.png")
        t0 = time.perf_counter()
        bpy.ops.render.render(write_still=True)
        log(f"EEVEE_NXT: {time.perf_counter()-t0:.2f}s")

        # 4. Cycles CPU OIDN render (640x360, 16 spp)
        scene.render.engine = 'CYCLES'
        scene.cycles.device = 'CPU'
        scene.cycles.samples = 16
        scene.cycles.use_adaptive_sampling = True
        scene.cycles.use_denoising = True
        scene.render.filepath = os.path.join(os.path.dirname(LOG), "_bench_cycles.png")
        t0 = time.perf_counter()
        bpy.ops.render.render(write_still=True)
        log(f"CYCLES   : {time.perf_counter()-t0:.2f}s")
    except Exception as e:
        log(f"ERR: {e}\n{traceback.format_exc()}")
    bpy.ops.wm.quit_blender()
    return None

bpy.app.timers.register(run_bench, first_interval=1.5)
"#;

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
) -> Result<String, String> {
    let py_path = cache_dir.join("_esplender_bench.py");
    let log_path = cache_dir.join("_esplender_bench.log");
    let _ = fs::create_dir_all(cache_dir);
    let _ = fs::remove_file(&log_path);
    fs::write(&py_path, BENCH_PY).map_err(|e| format!("Failed writing bench script: {e}"))?;

    let mut cmd = Command::new(blender_exe);
    cmd.current_dir(blender_exe.parent().unwrap_or_else(|| Path::new(".")));
    if factory_startup {
        cmd.arg("--factory-startup");
    }
    cmd.args(["--python"])
        .arg(&py_path)
        .env("ESPLENDER_BENCH_LOG", &log_path)
        .env("BLENDER_USER_CONFIG", config_dir)
        .env("BLENDER_USER_SCRIPTS", scripts_dir)
        .env("BLENDER_USER_DATAFILES", datafiles_dir);
    apply_backend_env(&mut cmd, backend, threads, cache_dir);

    println!("[esplender] Running benchmark [{label}] (foreground, watching)...");
    let t0 = Instant::now();
    let out = cmd
        .output()
        .map_err(|e| format!("Failed running benchmark: {e}"))?;
    let total_s = t0.elapsed().as_secs_f64();

    let result = fs::read_to_string(&log_path).unwrap_or_else(|_| {
        format!(
            "No benchmark log written (exit {:?})\n{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        )
    });

    // Clean temp bench artifacts
    let _ = fs::remove_file(&py_path);
    let _ = fs::remove_file(&log_path);
    for img in ["_bench_wb.png", "_bench_eevee.png", "_bench_cycles.png"] {
        let _ = fs::remove_file(cache_dir.join(img));
    }

    let formatted = format!("--- [{label}] total={total_s:.2}s ---\n{result}");
    println!("{formatted}");
    Ok(formatted)
}
