// Blender 3.6.23 LTS Anti-Lag Optimizer + Auto-Installed AI MCP Bridge ("esplender 3.6.23 LTS")
// Uses exact Blender 3.6 LTS RNA API (legacy EEVEE, Principled BSDF v1).
// Never modifies standard Blender installations or final render quality.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use crate::hardware::{compute_memory_budgets, Backend, HardwareReport, Profile};
use crate::mesa::apply_backend_env;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MCP_BRIDGE_PY: &str = include_str!("../../esplender-mcp/blender_addon/esplender_mcp_bridge.py");

pub fn build_optimizer_script(hw: &HardwareReport, backend: Backend, profile: Profile) -> String {
    let (cache_mb, undo_mb, undo_steps) = compute_memory_budgets(hw.total_ram_mb, profile);
    let is_light = backend.is_software() || hw.is_legacy_igpu;

    // On Intel HD 4000 / legacy iGPUs, keeping GPU subdiv OFF prevents older OpenSubdiv driver stalls.
    let (gl_tex_limit, aniso, viewport_aa, gpu_subdiv, region_overlap, show_outline, show_cavity, show_shadows,
         taa_vp, taa_render, shadow_cube, shadow_cascade, use_gtao, use_bloom, use_ssr, soft_shadows,
         vol_lights, vol_tile, simplify_subdiv, cycles_samples, adaptive_thr, max_bounces, tex_timeout) =
        match (profile, is_light) {
            (Profile::Ultra, _) => (
                "CLAMP_512", "FILTER_0", "OFF", false, false, false, false, false,
                4, 16, "256", "512", false, false, false, false,
                false, "16", 0, 32, 0.08, 4, 30,
            ),
            (Profile::Balanced, true) => (
                "CLAMP_1024", "FILTER_0", "OFF", false, false, false, false, false,
                8, 32, "512", "1024", false, false, false, false,
                false, "16", 1, 64, 0.05, 6, 45,
            ),
            (Profile::Balanced, false) => (
                "CLAMP_OFF", "FILTER_4", "FXAA", true, true, true, true, false,
                16, 64, "1024", "2048", true, true, false, true,
                true, "8", 3, 128, 0.03, 8, 60,
            ),
            (Profile::Quality, true) => (
                "CLAMP_2048", "FILTER_2", "FXAA", false, false, true, false, false,
                16, 64, "1024", "1024", true, false, false, true,
                false, "8", 2, 128, 0.03, 8, 60,
            ),
            (Profile::Quality, false) => (
                "CLAMP_OFF", "FILTER_8", "8", true, true, true, true, true,
                32, 128, "2048", "4096", true, true, true, true,
                true, "4", 4, 256, 0.02, 12, 60,
            ),
        };

    let cycles_gpu_hint = if !is_light { "AUTO" } else { "NONE" };

    format!(
r#"import bpy

def safe_set(obj, attr, val):
    if hasattr(obj, attr):
        try:
            setattr(obj, attr, val)
        except Exception as e:
            print(f"[esplender 3.6] skip {{attr}}={{val}}: {{e}}")

prefs = bpy.context.preferences

# --- System & Viewport Anti-Lag Tuning ---
safe_set(prefs.system, "memory_cache_limit", {cache_mb})
safe_set(prefs.system, "gl_texture_limit", "{gl_tex_limit}")
safe_set(prefs.system, "anisotropic_filter", "{aniso}")
safe_set(prefs.system, "viewport_aa", "{viewport_aa}")
safe_set(prefs.system, "use_gpu_subdivision", {gpu_subdiv})
safe_set(prefs.system, "use_region_overlap", {region_overlap})
safe_set(prefs.system, "use_overlay_smooth_wire", {not_light})
safe_set(prefs.system, "use_edit_mode_smooth_wire", {not_light})
safe_set(prefs.system, "texture_time_out", {tex_timeout})
safe_set(prefs.system, "vbo_time_out", {tex_timeout})

# --- Edit & UX Responsiveness ---
safe_set(prefs.edit, "undo_steps", {undo_steps})
safe_set(prefs.edit, "undo_memory_limit", {undo_mb})
safe_set(prefs.view, "smooth_view", 0)
safe_set(prefs.view, "show_statusbar_memory", True)
safe_set(prefs.view, "show_statusbar_stats", True)
safe_set(prefs.view, "show_statusbar_vram", {not_light})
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
    print("[esplender 3.6] cycles note:", e)

# --- Startup Scene Defaults ---
scene = bpy.context.scene
safe_set(scene.render, "threads_mode", "AUTO")
safe_set(scene.render, "engine", "BLENDER_EEVEE")
safe_set(scene.render, "use_persistent_data", True)
safe_set(scene.render, "use_simplify", {is_light_py})
safe_set(scene.render, "simplify_subdivision", {simplify_subdiv})
safe_set(scene.render, "simplify_subdivision_render", 4)

# --- Legacy EEVEE Tuning (Blender 3.6 LTS — Native Hardware GPU!) ---
ee = scene.eevee
safe_set(ee, "taa_samples", {taa_vp})
safe_set(ee, "taa_render_samples", {taa_render})
safe_set(ee, "use_taa_reprojection", True)
safe_set(ee, "use_gtao", {use_gtao_py})
safe_set(ee, "use_bloom", {use_bloom_py})
safe_set(ee, "use_ssr", {use_ssr_py})
safe_set(ee, "use_motion_blur", False)
safe_set(ee, "use_soft_shadows", {soft_shadows_py})
safe_set(ee, "use_shadow_high_bitdepth", False if {is_light_py} else True)
safe_set(ee, "shadow_cube_size", "{shadow_cube}")
safe_set(ee, "shadow_cascade_size", "{shadow_cascade}")
safe_set(ee, "use_volumetric_lights", {vol_lights_py})
safe_set(ee, "use_volumetric_shadows", False)
safe_set(ee, "volumetric_tile_size", "{vol_tile}")
safe_set(ee, "volumetric_samples", 16 if {is_light_py} else 64)

# --- Cycles CPU + OIDN Fast Defaults ---
cy = scene.cycles
safe_set(cy, "device", "CPU" if {is_light_py} else "GPU")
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

# --- Viewport 3D Shading Tuning ---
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

# NOTE: In Blender 3.6, calling save_homefile() in --background mode can serialize
# uninitialized viewport structs and crash Intel HD 4000 drivers in DRW_draw_view.
# Save ONLY userpref.blend here; apply empty-scene defaults in esplender_brand.py!
bpy.ops.wm.save_userpref()
print("[esplender 3.6] SAVED optimized userpref.blend (profile={profile_str}, backend={backend_str})")
"#,
        cache_mb = cache_mb,
        gl_tex_limit = gl_tex_limit,
        aniso = aniso,
        viewport_aa = viewport_aa,
        gpu_subdiv = py_bool(gpu_subdiv),
        region_overlap = py_bool(region_overlap),
        not_light = py_bool(!is_light),
        is_light_py = py_bool(is_light),
        tex_timeout = tex_timeout,
        undo_steps = undo_steps,
        undo_mb = undo_mb,
        cycles_gpu_hint = cycles_gpu_hint,
        simplify_subdiv = simplify_subdiv,
        taa_vp = taa_vp,
        taa_render = taa_render,
        use_gtao_py = py_bool(use_gtao),
        use_bloom_py = py_bool(use_bloom),
        use_ssr_py = py_bool(use_ssr),
        soft_shadows_py = py_bool(soft_shadows),
        shadow_cube = shadow_cube,
        shadow_cascade = shadow_cascade,
        vol_lights_py = py_bool(vol_lights),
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

pub fn install_startup_scripts(scripts_dir: &Path, backend: Backend, profile: Profile) -> Result<(), String> {
    let startup_dir = scripts_dir.join("startup");
    fs::create_dir_all(&startup_dir).map_err(|e| format!("Failed creating startup dir: {e}"))?;

    // 1. Install the universal esplender-mcp TCP bridge (auto-starts on 127.0.0.1:9877!)
    fs::write(startup_dir.join("esplender_mcp_bridge.py"), MCP_BRIDGE_PY)
        .map_err(|e| format!("Failed writing esplender_mcp_bridge.py: {e}"))?;

    // 2. Install the 1-click esplender Anti-Lag + MCP Control N-panel
    let code = format!(
r#"import gc
import bpy
import gpu


def _esplender_banner():
    try:
        print("==================================================")
        print("  esplender 3.6.23 LTS  |  profile={profile} | backend={backend}")
        print(f"  GL: {{gpu.platform.renderer_get()}} | {{gpu.platform.version_get()}}")
        print("  MCP Bridge: 127.0.0.1:9877")
        print("==================================================")
    except Exception:
        pass
    return None


def _hair_objects():
    return [
        o for o in bpy.data.objects
        if o.type == 'MESH' and (
            o.name.startswith("Hair_")
            or "strand" in o.name.lower()
            or "beard" in o.name.lower()
        )
    ]


class ESPLENDER36_OT_heavy_fast(bpy.types.Operator):
    bl_idname = "esplender.heavy_fast"
    bl_label = "Heavy Scene Mode (Max FPS)"

    def execute(self, context):
        sc = context.scene
        sc.render.use_simplify = True
        sc.render.simplify_subdivision = 0
        ee = sc.eevee
        ee.use_gtao = False
        ee.use_bloom = False
        ee.use_ssr = False
        ee.use_soft_shadows = False
        ee.use_volumetric_lights = False
        ee.taa_samples = 4
        if context.space_data and context.space_data.type == 'VIEW_3D':
            sh = context.space_data.shading
            sh.type = 'SOLID'
            sh.light = 'MATCAP'
            sh.show_object_outline = False
            sh.show_cavity = False
            sh.show_shadows = False
        self.report({{'INFO'}}, "Heavy Scene Mode ON")
        return {{'FINISHED'}}


class ESPLENDER36_OT_toggle_hair(bpy.types.Operator):
    bl_idname = "esplender.toggle_hair"
    bl_label = "Toggle Hair in Viewport"

    def execute(self, context):
        objs = _hair_objects()
        if not objs:
            self.report({{'INFO'}}, "No Hair_* objects found")
            return {{'CANCELLED'}}
        any_hidden = any(o.hide_viewport for o in objs)
        for o in objs:
            o.hide_viewport = not any_hidden
            o.hide_render = False
        self.report({{'INFO'}}, f"Hair viewport: {{'SHOWN' if any_hidden else 'HIDDEN'}}")
        return {{'FINISHED'}}


class ESPLENDER36_OT_fast_material(bpy.types.Operator):
    bl_idname = "esplender.fast_material"
    bl_label = "Material Preview (Fast)"

    def execute(self, context):
        sc = context.scene
        sc.render.use_simplify = True
        sc.render.simplify_subdivision = 0
        ee = sc.eevee
        ee.use_gtao = False
        ee.use_bloom = False
        ee.use_ssr = False
        ee.use_soft_shadows = False
        ee.shadow_cube_size = '256'
        ee.shadow_cascade_size = '512'
        ee.taa_samples = 4
        if context.space_data and context.space_data.type == 'VIEW_3D':
            sh = context.space_data.shading
            sh.type = 'MATERIAL'
            sh.use_scene_lights = False
            sh.use_scene_world = False
        self.report({{'INFO'}}, "Fast Material Preview ON")
        return {{'FINISHED'}}


class ESPLENDER36_OT_free_ram(bpy.types.Operator):
    bl_idname = "esplender.free_ram"
    bl_label = "Free Unused RAM"

    def execute(self, context):
        try:
            bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)
        except Exception:
            pass
        self.report({{'INFO'}}, f"Cleaned unused data (GC={{gc.collect()}})")
        return {{'FINISHED'}}


class ESPLENDER36_PT_panel(bpy.types.Panel):
    bl_label = "esplender 3.6 + MCP"
    bl_idname = "ESPLENDER36_PT_panel"
    bl_space_type = 'VIEW_3D'
    bl_region_type = 'UI'
    bl_category = 'esplender'

    def draw(self, context):
        layout = self.layout
        sc = context.scene
        col = layout.column(align=True)
        col.operator("esplender.heavy_fast", icon='MOD_DECIM')
        col.operator("esplender.toggle_hair", icon='STRANDS')
        col.operator("esplender.fast_material", icon='MATERIAL')
        layout.separator()
        layout.prop(sc.render, "use_simplify", text="Viewport Simplify")
        if sc.render.use_simplify:
            layout.prop(sc.render, "simplify_subdivision", text="VP Subdiv Limit")
        layout.separator()
        layout.operator("esplender.free_ram", icon='TRASH')
        layout.separator()
        box = layout.box()
        import esplender_mcp_bridge as _mb
        running = _mb.is_running()
        box.label(text=f"MCP: {{'ON (127.0.0.1:9877)' if running else 'OFF'}}", icon='LINKED' if running else 'UNLINKED')
        row = box.row(align=True)
        row.operator("esplender_mcp.start", text="Start")
        row.operator("esplender_mcp.stop", text="Stop")


_CLASSES = (
    ESPLENDER36_OT_heavy_fast,
    ESPLENDER36_OT_toggle_hair,
    ESPLENDER36_OT_fast_material,
    ESPLENDER36_OT_free_ram,
    ESPLENDER36_PT_panel,
)


@bpy.app.handlers.persistent
def _esplender_apply_empty_defaults(_dummy=None):
    try:
        # Only tune brand-new unsaved startup scenes (never overwrite user .blend projects!)
        if bpy.data.filepath:
            return
        sc = bpy.context.scene
        sc.render.engine = 'BLENDER_EEVEE'
        sc.render.use_persistent_data = True
        sc.render.use_simplify = True
        sc.render.simplify_subdivision = 0 if "{profile}" == "ultra" else 1
        sc.render.simplify_subdivision_render = 4
        ee = sc.eevee
        ee.taa_samples = 4 if "{profile}" == "ultra" else 8
        ee.use_gtao = False if "{profile}" == "ultra" else ee.use_gtao
        ee.use_bloom = False if "{profile}" == "ultra" else ee.use_bloom
        ee.use_ssr = False if "{profile}" == "ultra" else ee.use_ssr
        ee.use_soft_shadows = False if "{profile}" == "ultra" else ee.use_soft_shadows
        ee.use_volumetric_lights = False if "{profile}" == "ultra" else ee.use_volumetric_lights
        ee.shadow_cube_size = '256' if "{profile}" == "ultra" else '512'
        ee.shadow_cascade_size = '512' if "{profile}" == "ultra" else '1024'
        for scr in bpy.data.screens:
            for a in scr.areas:
                if a.type == 'VIEW_3D':
                    for sp in a.spaces:
                        if sp.type == 'VIEW_3D':
                            sh = sp.shading
                            sh.type = 'SOLID'
                            sh.light = 'MATCAP' if "{profile}" == "ultra" else 'STUDIO'
                            sh.show_object_outline = False
                            sh.show_cavity = False
                            sh.show_shadows = False
    except Exception as e:
        print("[esplender 3.6] startup defaults note:", e)


def register():
    for cls in _CLASSES:
        bpy.utils.register_class(cls)
    if not bpy.app.background:
        bpy.app.timers.register(_esplender_banner, first_interval=0.5)
        if _esplender_apply_empty_defaults not in bpy.app.handlers.load_post:
            bpy.app.handlers.load_post.append(_esplender_apply_empty_defaults)
        bpy.app.timers.register(lambda: (_esplender_apply_empty_defaults(), None)[1], first_interval=0.2)


def unregister():
    if _esplender_apply_empty_defaults in bpy.app.handlers.load_post:
        bpy.app.handlers.load_post.remove(_esplender_apply_empty_defaults)
    for cls in reversed(_CLASSES):
        bpy.utils.unregister_class(cls)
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

    install_startup_scripts(scripts_dir, backend, profile)?;

    let py_path = config_dir.join("_esplender36_optimize.py");
    fs::write(&py_path, build_optimizer_script(hw, backend, profile))
        .map_err(|e| format!("Failed writing optimizer script: {e}"))?;

    let mut cmd = Command::new(blender_exe);
    cmd.current_dir(blender_exe.parent().unwrap_or_else(|| Path::new(".")))
        .args(["--background", "--factory-startup", "--python"])
        .arg(&py_path)
        .creation_flags(CREATE_NO_WINDOW)
        .env("BLENDER_USER_CONFIG", config_dir)
        .env("BLENDER_USER_SCRIPTS", scripts_dir)
        .env("BLENDER_USER_DATAFILES", datafiles_dir);
    apply_backend_env(&mut cmd, backend, threads, cache_dir);

    let out = cmd
        .output()
        .map_err(|e| format!("Failed running Blender 3.6 optimizer: {e}"))?;
    let _ = fs::remove_file(&py_path);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() || !stdout.contains("SAVED optimized") {
        return Err(format!(
            "Blender 3.6 optimizer failed (exit {:?}):\n{}\n{}",
            out.status.code(),
            stdout,
            stderr
        ));
    }
    Ok(())
}
