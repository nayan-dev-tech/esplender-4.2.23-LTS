// Advanced Blender 4.2.23 LTS Optimizer & Separate-App Branding ("esplender 4.2.23 LTS")
// Isolates config, scripts, datafiles & shader cache completely from standard Blender.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::hardware::{compute_memory_budgets, Backend, HardwareReport, Profile};
use crate::mesa::apply_backend_env;

pub fn build_optimizer_script(hw: &HardwareReport, backend: Backend, profile: Profile) -> String {
    let (cache_mb, undo_mb, undo_steps) = compute_memory_budgets(hw.total_ram_mb, profile);
    let is_sw = backend.is_software();

    let (gl_tex_limit, aniso, viewport_aa, gpu_subdiv, region_overlap, show_outline, show_cavity, show_shadows,
         taa_vp, taa_render, shadow_res, shadow_pool, vol_tile, simplify_subdiv, cycles_samples, adaptive_thr, max_bounces) =
        match (profile, is_sw) {
            (Profile::Ultra, _) => (
                "CLAMP_1024", "FILTER_0", "OFF", false, false, false, false, false,
                4, 8, 0.25, "64", "16", 1, 32, 0.08, 4,
            ),
            (Profile::Balanced, true) => (
                "CLAMP_2048", "FILTER_0", "OFF", false, false, false, false, false,
                8, 16, 0.5, "128", "16", 2, 64, 0.05, 6,
            ),
            (Profile::Balanced, false) => (
                "CLAMP_OFF", "FILTER_4", "FXAA", true, true, true, true, false,
                16, 32, 0.75, "256", "8", 3, 128, 0.03, 8,
            ),
            (Profile::Quality, true) => (
                "CLAMP_4096", "FILTER_2", "FXAA", false, false, true, false, false,
                16, 32, 0.75, "256", "8", 3, 128, 0.03, 8,
            ),
            (Profile::Quality, false) => (
                "CLAMP_OFF", "FILTER_8", "8", true, true, true, true, true,
                32, 64, 1.0, "512", "4", 4, 256, 0.02, 12,
            ),
        };

    let cycles_gpu_hint = if !is_sw { "AUTO" } else { "NONE" };
    let use_raytracing = !is_sw && matches!(profile, Profile::Quality);

    format!(
r#"import bpy

def safe_set(obj, attr, val):
    if hasattr(obj, attr):
        try:
            setattr(obj, attr, val)
        except Exception as e:
            print(f"[esplender] skip {{attr}}={{val}}: {{e}}")

prefs = bpy.context.preferences

# --- System & Viewport Anti-Lag Tuning ---
safe_set(prefs.system, "memory_cache_limit", {cache_mb})
safe_set(prefs.system, "gl_texture_limit", "{gl_tex_limit}")
safe_set(prefs.system, "anisotropic_filter", "{aniso}")
safe_set(prefs.system, "viewport_aa", "{viewport_aa}")
safe_set(prefs.system, "use_gpu_subdivision", {gpu_subdiv})
safe_set(prefs.system, "use_region_overlap", {region_overlap})
safe_set(prefs.system, "use_overlay_smooth_wire", {not_sw})
safe_set(prefs.system, "texture_time_out", 60)
safe_set(prefs.system, "vbo_time_out", 60)

# --- Edit & UX Responsiveness ---
safe_set(prefs.edit, "undo_steps", {undo_steps})
safe_set(prefs.edit, "undo_memory_limit", {undo_mb})
safe_set(prefs.view, "smooth_view", 0)
safe_set(prefs.view, "show_statusbar_memory", True)
safe_set(prefs.view, "show_statusbar_stats", True)
safe_set(prefs.view, "show_statusbar_vram", {not_sw})
safe_set(prefs.view, "show_splash", True)

# --- Cycles Device Config ---
try:
    cp = prefs.addons['cycles'].preferences
    if "{cycles_gpu_hint}" == "NONE":
        cp.compute_device_type = 'NONE'
    else:
        for dt in ('OPTIX', 'CUDA', 'HIP', 'ONEAPI', 'NONE'):
            try:
                cp.compute_device_type = dt
                cp.get_devices()
                if dt == 'NONE' or any(d.type == dt for d in cp.devices):
                    for d in cp.devices:
                        d.use = (d.type == dt) or (dt == 'NONE')
                    break
            except Exception:
                continue
except Exception as e:
    print("[esplender] cycles config note:", e)

# --- Startup Scene Defaults ---
scene = bpy.context.scene
safe_set(scene.render, "threads_mode", "AUTO")
safe_set(scene.render, "engine", "BLENDER_EEVEE_NEXT")
safe_set(scene.render, "use_persistent_data", True)
safe_set(scene.render, "use_simplify", {is_sw_py})
safe_set(scene.render, "simplify_subdivision", {simplify_subdiv})
safe_set(scene.render, "simplify_subdivision_render", 4)

# --- EEVEE Next Anti-Lag Tuning ---
ee = scene.eevee
safe_set(ee, "taa_samples", {taa_vp})
safe_set(ee, "taa_render_samples", {taa_render})
safe_set(ee, "use_taa_reprojection", True)
safe_set(ee, "use_raytracing", {use_rt_py})
safe_set(ee, "shadow_resolution_scale", {shadow_res})
safe_set(ee, "shadow_pool_size", "{shadow_pool}")
safe_set(ee, "use_shadow_jitter_viewport", False)
safe_set(ee, "use_volumetric_shadows", False)
safe_set(ee, "volumetric_tile_size", "{vol_tile}")
safe_set(ee, "gi_diffuse_bounces", 1)

# --- Cycles Ready-to-Use Fast Defaults ---
cy = scene.cycles
safe_set(cy, "device", "CPU" if {is_sw_py} else "GPU")
safe_set(cy, "samples", {cycles_samples})
safe_set(cy, "use_adaptive_sampling", True)
safe_set(cy, "adaptive_threshold", {adaptive_thr})
safe_set(cy, "max_bounces", {max_bounces})
safe_set(cy, "diffuse_bounces", 3)
safe_set(cy, "glossy_bounces", 3)
safe_set(cy, "transmission_bounces", 4)
safe_set(cy, "transparent_max_bounces", 4)
safe_set(cy, "use_denoising", True)
safe_set(cy, "denoiser", "OPENIMAGEDENOISE")
safe_set(cy, "denoising_input_passes", "RGB_ALBEDO_NORMAL")

# --- Viewport 3D Shading Tuning (Fast & Smooth Orbit!) ---
for screen in bpy.data.screens:
    for area in screen.areas:
        if area.type == 'VIEW_3D':
            for space in area.spaces:
                if space.type == 'VIEW_3D':
                    sh = space.shading
                    safe_set(sh, "type", "SOLID")
                    safe_set(sh, "light", "MATCAP" if "{profile_str}" == "ultra" else "STUDIO")
                    safe_set(sh, "show_object_outline", {show_outline_py})
                    safe_set(sh, "show_cavity", {show_cavity_py})
                    safe_set(sh, "show_shadows", {show_shadows_py})
                    safe_set(sh, "use_scene_lights", False)
                    safe_set(sh, "use_scene_world", False)

bpy.ops.wm.save_userpref()
bpy.ops.wm.save_homefile()
print("[esplender] SAVED optimized userpref.blend & startup.blend (profile={profile_str}, backend={backend_str})")
"#,
        cache_mb = cache_mb,
        gl_tex_limit = gl_tex_limit,
        aniso = aniso,
        viewport_aa = viewport_aa,
        gpu_subdiv = py_bool(gpu_subdiv),
        region_overlap = py_bool(region_overlap),
        not_sw = py_bool(!is_sw),
        is_sw_py = py_bool(is_sw),
        undo_steps = undo_steps,
        undo_mb = undo_mb,
        cycles_gpu_hint = cycles_gpu_hint,
        simplify_subdiv = simplify_subdiv,
        taa_vp = taa_vp,
        taa_render = taa_render,
        use_rt_py = py_bool(use_raytracing),
        shadow_res = shadow_res,
        shadow_pool = shadow_pool,
        vol_tile = vol_tile,
        cycles_samples = cycles_samples,
        adaptive_thr = adaptive_thr,
        max_bounces = max_bounces,
        profile_str = profile.as_str(),
        backend_str = backend.as_str(),
        show_outline_py = py_bool(show_outline),
        show_cavity_py = py_bool(show_cavity),
        show_shadows_py = py_bool(show_shadows),
    )
}

fn py_bool(b: bool) -> &'static str {
    if b { "True" } else { "False" }
}

pub fn install_branding_startup(scripts_dir: &Path, backend: Backend, profile: Profile) -> Result<(), String> {
    let startup_dir = scripts_dir.join("startup");
    fs::create_dir_all(&startup_dir).map_err(|e| format!("Failed creating startup dir: {e}"))?;
    let code = format!(
r#"import bpy, gpu
from bpy.app.handlers import persistent

def _esplender_banner():
    try:
        print("==================================================")
        print("  esplender 4.2.23 LTS  |  profile={profile} | backend={backend}")
        print(f"  GL: {{gpu.platform.renderer_get()}} | {{gpu.platform.version_get()}}")
        print("==================================================")
    except Exception:
        pass
    return None

def register():
    bpy.app.timers.register(_esplender_banner, first_interval=0.5)

def unregister():
    pass
"#,
        profile = profile.as_str(),
        backend = backend.display_name(),
    );
    fs::write(startup_dir.join("esplender_brand.py"), code)
        .map_err(|e| format!("Failed writing esplender_brand.py: {e}"))?;
    Ok(())
}

pub fn apply_optimization(
    blender_exe: &Path,
    config_dir: &Path,
    scripts_dir: &Path,
    datafiles_dir: &Path,
    cache_dir: &Path,
    hw: &HardwareReport,
    backend: Backend,
    threads: usize,
    profile: Profile,
) -> Result<(), String> {
    fs::create_dir_all(config_dir).map_err(|e| format!("Failed creating config dir: {e}"))?;
    fs::create_dir_all(scripts_dir).map_err(|e| format!("Failed creating scripts dir: {e}"))?;
    fs::create_dir_all(datafiles_dir).map_err(|e| format!("Failed creating datafiles dir: {e}"))?;
    fs::create_dir_all(cache_dir).map_err(|e| format!("Failed creating cache dir: {e}"))?;

    install_branding_startup(scripts_dir, backend, profile)?;

    let py_path = config_dir.join("_esplender_optimize.py");
    let script = build_optimizer_script(hw, backend, profile);
    fs::write(&py_path, script).map_err(|e| format!("Failed writing optimizer script: {e}"))?;

    let mut cmd = Command::new(blender_exe);
    cmd.current_dir(blender_exe.parent().unwrap_or_else(|| Path::new(".")))
        .args(["--background", "--factory-startup", "--python"])
        .arg(&py_path)
        .env("BLENDER_USER_CONFIG", config_dir)
        .env("BLENDER_USER_SCRIPTS", scripts_dir)
        .env("BLENDER_USER_DATAFILES", datafiles_dir);
    apply_backend_env(&mut cmd, backend, threads, cache_dir);

    println!(
        "[esplender] Applying '{}' profile into isolated config ({})...",
        profile.as_str(),
        config_dir.display()
    );
    let out = cmd
        .output()
        .map_err(|e| format!("Failed running Blender optimizer: {e}"))?;

    let _ = fs::remove_file(&py_path);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() || !stdout.contains("SAVED optimized") {
        return Err(format!(
            "Blender optimizer failed (exit {:?}):\n{}\n{}",
            out.status.code(),
            stdout,
            stderr
        ));
    }
    println!(
        "[esplender] Saved isolated userpref.blend & startup.blend (zero impact on standard Blender)!"
    );
    Ok(())
}
