# esplender-mcp bridge add-on (universal Blender 3.6 LTS & 4.2 LTS!)
# Loopback-only (127.0.0.1:9877) JSON-lines TCP server, zero external dependencies.
# Safe main-thread execution via bpy.app.timers queue with automatic undo steps.

bl_info = {
    "name": "esplender MCP Bridge (3.6 & 4.2 LTS)",
    "author": "nayan-dev-tech",
    "version": (1, 0, 0),
    "blender": (3, 6, 0),
    "location": "View3D > Sidebar > esplender",
    "description": "Connects any MCP AI client (Antigravity, Claude, Cursor, Cline) to Blender 3.6/4.2 LTS via esplender-mcp.",
    "category": "Interface",
}

import io
import json
import math
import os
import queue
import socket
import sys
import tempfile
import threading
import traceback
from contextlib import redirect_stdout, redirect_stderr

import bpy
import bmesh
from mathutils import Vector, Euler

HOST = os.environ.get("ESPLENDER_MCP_HOST", "127.0.0.1")
PORT = int(os.environ.get("ESPLENDER_MCP_PORT", "9877"))

_server_sock = None
_server_thread = None
_running = False
_cmd_queue = queue.Queue()
_timer_registered = False


def is_running():
    return _running


def _is_blender_4():
    return bpy.app.version[0] >= 4


def _set_input(node, names, value):
    for name in names:
        sock = node.inputs.get(name)
        if sock is not None:
            sock.default_value = value
            return sock
    return None


def _get_input(node, names):
    for name in names:
        sock = node.inputs.get(name)
        if sock is not None:
            return sock
    return None


def _ensure_collection(name):
    if not name:
        return bpy.context.scene.collection
    col = bpy.data.collections.get(name)
    if col is None:
        col = bpy.data.collections.new(name)
        bpy.context.scene.collection.children.link(col)
    return col


def _move_to_collection(obj, col):
    for c in list(obj.users_collection):
        c.objects.unlink(obj)
    col.objects.link(obj)


def _get_obj(name):
    if not name:
        return bpy.context.active_object
    obj = bpy.data.objects.get(name)
    if obj is None:
        raise ValueError(f"Object not found: {name}")
    return obj


def _op_ping(_params):
    gl_renderer = "headless"
    gl_version = ""
    try:
        import gpu
        gl_renderer = gpu.platform.renderer_get()
        gl_version = gpu.platform.version_get()
    except Exception:
        pass
    return {
        "ok": True,
        "blender_version": bpy.app.version_string,
        "filepath": bpy.data.filepath,
        "engine": bpy.context.scene.render.engine,
        "gl_renderer": gl_renderer,
        "gl_version": gl_version,
        "objects": len(bpy.data.objects),
        "meshes": len(bpy.data.meshes),
        "materials": len(bpy.data.materials),
        "images": len(bpy.data.images),
        "is_dirty": bpy.data.is_dirty,
        "port": PORT,
    }


def _op_scene_overview(params):
    limit = int(params.get("limit", 100))
    objs = []
    for o in list(bpy.data.objects)[:limit]:
        entry = {
            "name": o.name,
            "type": o.type,
            "loc": [round(x, 4) for x in o.location],
            "dims": [round(x, 4) for x in o.dimensions],
            "hidden": bool(o.hide_viewport),
            "mats": [m.name for m in o.data.materials if m] if hasattr(o.data, "materials") else [],
            "mods": [f"{m.name}:{m.type}" for m in o.modifiers],
        }
        if o.type == "MESH" and o.data:
            entry["verts"] = len(o.data.vertices)
            entry["faces"] = len(o.data.polygons)
        objs.append(entry)
    return {
        "scene": bpy.context.scene.name,
        "engine": bpy.context.scene.render.engine,
        "object_count": len(bpy.data.objects),
        "collections": [c.name for c in bpy.data.collections],
        "materials": [m.name for m in bpy.data.materials],
        "objects": objs,
    }


def _op_create_primitive(params):
    kind = str(params.get("kind", "cube")).lower()
    name = params.get("name")
    loc = tuple(float(x) for x in params.get("location", [0, 0, 0]))
    rot = tuple(math.radians(float(x)) for x in params.get("rotation_deg", [0, 0, 0]))
    scale = tuple(float(x) for x in params.get("scale", [1, 1, 1]))
    size = float(params.get("size", 2.0))
    segments = int(params.get("segments", 32))
    smooth = bool(params.get("smooth", False))
    coll = params.get("collection")

    bpy.ops.object.select_all(action='DESELECT')
    if kind == "cube":
        bpy.ops.mesh.primitive_cube_add(size=size, location=loc, rotation=rot)
    elif kind in ("uv_sphere", "sphere"):
        bpy.ops.mesh.primitive_uv_sphere_add(segments=segments, ring_count=max(8, segments // 2), radius=size * 0.5, location=loc, rotation=rot)
    elif kind == "ico_sphere":
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=min(5, max(1, int(params.get("subdivisions", 3)))), radius=size * 0.5, location=loc, rotation=rot)
    elif kind == "cylinder":
        bpy.ops.mesh.primitive_cylinder_add(vertices=segments, radius=size * 0.5, depth=size, location=loc, rotation=rot)
    elif kind == "cone":
        bpy.ops.mesh.primitive_cone_add(vertices=segments, radius1=size * 0.5, depth=size, location=loc, rotation=rot)
    elif kind == "torus":
        bpy.ops.mesh.primitive_torus_add(major_segments=segments, minor_segments=max(8, segments // 2), location=loc, rotation=rot)
    elif kind == "plane":
        bpy.ops.mesh.primitive_plane_add(size=size, location=loc, rotation=rot)
    elif kind == "grid":
        bpy.ops.mesh.primitive_grid_add(x_subdivisions=segments, y_subdivisions=segments, size=size, location=loc, rotation=rot)
    elif kind in ("monkey", "suzanne"):
        bpy.ops.mesh.primitive_monkey_add(size=size, location=loc, rotation=rot)
    elif kind == "text":
        bpy.ops.object.text_add(location=loc, rotation=rot)
        bpy.context.active_object.data.body = str(params.get("text", "Text"))
    elif kind == "camera":
        bpy.ops.object.camera_add(location=loc, rotation=rot)
        if params.get("lens"):
            bpy.context.active_object.data.lens = float(params["lens"])
        if params.get("set_active", True):
            bpy.context.scene.camera = bpy.context.active_object
    elif kind == "light":
        ltype = str(params.get("light_type", "AREA")).upper()
        bpy.ops.object.light_add(type=ltype, location=loc, rotation=rot)
        bpy.context.active_object.data.energy = float(params.get("energy", 100.0))
        if params.get("color"):
            bpy.context.active_object.data.color = tuple(float(x) for x in params["color"][:3])
    else:
        raise ValueError(f"Unknown primitive kind: {kind}")

    obj = bpy.context.active_object
    if name:
        obj.name = name
    obj.scale = scale
    if coll:
        _move_to_collection(obj, _ensure_collection(coll))
    if smooth and obj.type == "MESH":
        bpy.ops.object.shade_smooth()
    return {"created": obj.name, "type": obj.type, "loc": list(obj.location)}


def _op_transform_object(params):
    action = str(params.get("action", "set")).lower()
    obj = _get_obj(params.get("object"))
    if action == "delete":
        name = obj.name
        bpy.data.objects.remove(obj, do_unlink=True)
        return {"deleted": name}
    if action == "rename":
        obj.name = str(params["new_name"])
        return {"name": obj.name}
    if action == "duplicate":
        copy = obj.copy()
        if obj.data and not params.get("linked", False):
            copy.data = obj.data.copy()
        if params.get("new_name"):
            copy.name = str(params["new_name"])
        bpy.context.scene.collection.objects.link(copy)
        return {"duplicated": copy.name}
    if action == "parent":
        parent = _get_obj(params["parent"])
        obj.parent = parent
        obj.matrix_parent_inverse = parent.matrix_world.inverted()
        return {"object": obj.name, "parent": parent.name}
    if action == "apply_transforms":
        bpy.ops.object.select_all(action='DESELECT')
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.transform_apply(location=bool(params.get("location", False)), rotation=bool(params.get("rotation", True)), scale=bool(params.get("scale", True)))
        return {"applied": obj.name}
    if action == "origin_to_geometry":
        bpy.ops.object.select_all(action='DESELECT')
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.origin_set(type='ORIGIN_GEOMETRY', center='BOUNDS')
        return {"origin_updated": obj.name}

    if "location" in params:
        obj.location = tuple(float(x) for x in params["location"])
    if "rotation_deg" in params:
        obj.rotation_euler = Euler(tuple(math.radians(float(x)) for x in params["rotation_deg"]), 'XYZ')
    if "scale" in params:
        obj.scale = tuple(float(x) for x in params["scale"])
    if "hide_viewport" in params:
        obj.hide_viewport = bool(params["hide_viewport"])
    if "hide_render" in params:
        obj.hide_render = bool(params["hide_render"])
    return {"object": obj.name, "loc": [round(x, 4) for x in obj.location], "scale": [round(x, 4) for x in obj.scale]}


def _op_mesh_edit(params):
    obj = _get_obj(params.get("object"))
    if obj.type != "MESH":
        raise ValueError(f"{obj.name} is not a MESH")
    action = str(params["action"]).lower()

    bpy.ops.object.select_all(action='DESELECT')
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj

    if action == "shade_smooth":
        bpy.ops.object.shade_smooth()
    elif action == "shade_flat":
        bpy.ops.object.shade_flat()
    elif action == "triangulate":
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        bm.to_mesh(obj.data)
        bm.free()
        obj.data.update()
    elif action == "recalc_normals":
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        bm.to_mesh(obj.data)
        bm.free()
        obj.data.update()
    elif action == "merge_by_distance":
        dist = float(params.get("distance", 0.0001))
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=dist)
        bm.to_mesh(obj.data)
        bm.free()
        obj.data.update()
    elif action == "bevel":
        offset = float(params.get("offset", 0.03))
        segments = int(params.get("segments", 2))
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=offset, segments=segments, affect='EDGES', clamp_overlap=True)
        bm.to_mesh(obj.data)
        bm.free()
        obj.data.update()
    elif action == "extrude_faces":
        dist = float(params.get("distance", 0.2))
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        res = bmesh.ops.extrude_face_region(bm, geom=bm.faces[:])
        verts = [g for g in res["geom"] if isinstance(g, bmesh.types.BMVert)]
        for v in verts:
            v.co += v.normal * dist
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        bm.to_mesh(obj.data)
        bm.free()
        obj.data.update()
    elif action == "inset_faces":
        thickness = float(params.get("thickness", 0.05))
        depth = float(params.get("depth", 0.0))
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        bmesh.ops.inset_individual(bm, faces=bm.faces[:], thickness=thickness, depth=depth)
        bm.to_mesh(obj.data)
        bm.free()
        obj.data.update()
    elif action == "boolean":
        other = _get_obj(params["other"])
        op = str(params.get("operation", "DIFFERENCE")).upper()
        mod = obj.modifiers.new(name="_MCP_BOOL", type='BOOLEAN')
        mod.operation = op
        mod.object = other
        bpy.ops.object.modifier_apply(modifier=mod.name)
    elif action == "join":
        others = params.get("others", [])
        for o_name in others:
            _get_obj(o_name).select_set(True)
        bpy.ops.object.join()
    else:
        raise ValueError(f"Unknown mesh_edit action: {action}")

    return {"object": obj.name, "action": action, "verts": len(obj.data.vertices), "faces": len(obj.data.polygons)}


def _op_manage_modifier(params):
    obj = _get_obj(params.get("object"))
    action = str(params.get("action", "add")).lower()
    if action == "add":
        mtype = str(params["type"]).upper()
        mname = str(params.get("name", mtype))
        mod = obj.modifiers.new(name=mname, type=mtype)
        for k, v in (params.get("settings") or {}).items():
            if hasattr(mod, k):
                if k == "object" and isinstance(v, str):
                    setattr(mod, k, _get_obj(v))
                else:
                    setattr(mod, k, v)
        return {"object": obj.name, "modifier": mod.name, "type": mod.type}
    if action == "apply":
        mname = str(params["name"])
        bpy.ops.object.select_all(action='DESELECT')
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.modifier_apply(modifier=mname)
        return {"object": obj.name, "applied": mname}
    if action == "remove":
        mname = str(params["name"])
        mod = obj.modifiers.get(mname)
        if mod:
            obj.modifiers.remove(mod)
        return {"object": obj.name, "removed": mname}
    if action == "set":
        mod = obj.modifiers.get(str(params["name"]))
        if mod is None:
            raise ValueError(f"Modifier not found: {params['name']}")
        for k, v in (params.get("settings") or {}).items():
            if hasattr(mod, k):
                setattr(mod, k, v)
        return {"object": obj.name, "updated": mod.name}
    raise ValueError(f"Unknown modifier action: {action}")


def _op_create_pbr_material(params):
    name = str(params.get("name", "MCP_Material"))
    base_color = tuple(float(x) for x in params.get("base_color", [0.7, 0.7, 0.7, 1.0]))
    if len(base_color) == 3:
        base_color = (base_color[0], base_color[1], base_color[2], 1.0)
    metallic = float(params.get("metallic", 0.0))
    roughness = float(params.get("roughness", 0.5))
    variation = float(params.get("variation", 0.18))
    bump_strength = float(params.get("bump_strength", 0.12))
    noise_scale = float(params.get("noise_scale", 14.0))
    subsurface = float(params.get("subsurface", 0.0))
    coat = float(params.get("coat", 0.0))
    emission_color = params.get("emission_color")
    emission_strength = float(params.get("emission_strength", 0.0))

    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (600, 0)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (260, 0)
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    # Cross-version Principled BSDF sockets (3.6 LTS v1 & 4.2 LTS v2!)
    _set_input(bsdf, ["Metallic"], metallic)
    _set_input(bsdf, ["Specular IOR Level", "Specular"], float(params.get("specular", 0.5)))
    _set_input(bsdf, ["Subsurface Weight", "Subsurface"], subsurface)
    _set_input(bsdf, ["Coat Weight", "Clearcoat"], coat)
    if emission_color and len(emission_color) >= 3:
        ec = tuple(float(x) for x in emission_color[:3]) + (1.0,)
        _set_input(bsdf, ["Emission Color", "Emission"], ec)
        _set_input(bsdf, ["Emission Strength"], emission_strength)

    # Anti-plastic procedural breakup (albedo variation + roughness breakup + micro bump)
    if variation > 0.001 or bump_strength > 0.001:
        tc = nt.nodes.new("ShaderNodeTexCoord")
        tc.location = (-700, 0)
        noise = nt.nodes.new("ShaderNodeTexNoise")
        noise.location = (-460, 40)
        noise.inputs["Scale"].default_value = noise_scale
        noise.inputs["Detail"].default_value = 6.0
        noise.inputs["Roughness"].default_value = 0.62
        nt.links.new(tc.outputs["Object"], noise.inputs["Vector"])

        dark = (max(0.0, base_color[0] * (1.0 - variation)), max(0.0, base_color[1] * (1.0 - variation)), max(0.0, base_color[2] * (1.0 - variation)), 1.0)
        lite = (min(1.0, base_color[0] * (1.0 + variation * 0.65)), min(1.0, base_color[1] * (1.0 + variation * 0.65)), min(1.0, base_color[2] * (1.0 + variation * 0.65)), 1.0)
        ramp = nt.nodes.new("ShaderNodeValToRGB")
        ramp.location = (-200, 220)
        ramp.color_ramp.elements[0].position = 0.25
        ramp.color_ramp.elements[0].color = dark
        ramp.color_ramp.elements[1].position = 0.78
        ramp.color_ramp.elements[1].color = lite
        nt.links.new(noise.outputs["Fac"], ramp.inputs["Fac"])
        nt.links.new(ramp.outputs["Color"], bsdf.inputs["Base Color"])

        r_ramp = nt.nodes.new("ShaderNodeMapRange")
        r_ramp.location = (-200, -20)
        r_ramp.inputs["To Min"].default_value = max(0.04, roughness - variation * 0.6)
        r_ramp.inputs["To Max"].default_value = min(0.98, roughness + variation * 0.6)
        nt.links.new(noise.outputs["Fac"], r_ramp.inputs["Value"])
        nt.links.new(r_ramp.outputs["Result"], bsdf.inputs["Roughness"])

        if bump_strength > 0.001:
            bump = nt.nodes.new("ShaderNodeBump")
            bump.location = (0, -200)
            bump.inputs["Strength"].default_value = bump_strength
            bump.inputs["Distance"].default_value = 0.01
            nt.links.new(noise.outputs["Fac"], bump.inputs["Height"])
            nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    else:
        bsdf.inputs["Base Color"].default_value = base_color
        bsdf.inputs["Roughness"].default_value = roughness

    assign_to = params.get("assign_to")
    if assign_to:
        obj = _get_obj(assign_to)
        if obj.data.materials:
            obj.data.materials[0] = mat
        else:
            obj.data.materials.append(mat)
    return {"material": mat.name, "blender_v4_sockets": _is_blender_4(), "assigned_to": assign_to}


def _op_assign_material(params):
    obj = _get_obj(params.get("object"))
    mat = bpy.data.materials.get(str(params["material"]))
    if mat is None:
        raise ValueError(f"Material not found: {params['material']}")
    slot = int(params.get("slot", 0))
    if slot < len(obj.data.materials):
        obj.data.materials[slot] = mat
    else:
        obj.data.materials.append(mat)
    return {"object": obj.name, "material": mat.name, "slot": slot}


def _op_inspect_datablock(params):
    target = str(params.get("target", "scene"))
    if target == "scene":
        sc = bpy.context.scene
        return {"name": sc.name, "engine": sc.render.engine, "fps": sc.render.fps, "res": [sc.render.resolution_x, sc.render.resolution_y]}
    kind, _, name = target.partition(":")
    coll_map = {
        "object": bpy.data.objects, "mesh": bpy.data.meshes, "material": bpy.data.materials,
        "camera": bpy.data.cameras, "light": bpy.data.lights, "image": bpy.data.images,
        "collection": bpy.data.collections,
    }
    db = coll_map.get(kind.lower())
    if db is None:
        raise ValueError(f"Unknown datablock kind: {kind}")
    item = db.get(name)
    if item is None:
        raise ValueError(f"Not found: {target}")
    info = {"target": target, "type": type(item).__name__}
    for attr in ("location", "rotation_euler", "scale", "dimensions", "hide_viewport", "hide_render", "energy", "lens"):
        if hasattr(item, attr):
            val = getattr(item, attr)
            info[attr] = [round(float(x), 4) for x in val] if hasattr(val, "__iter__") and not isinstance(val, str) else val
    return info


def _op_viewport_capture(params):
    angle = str(params.get("angle", "three_quarter")).lower()
    width = int(params.get("width", 640))
    height = int(params.get("height", 360))
    engine = params.get("engine") or "BLENDER_WORKBENCH"
    out_path = params.get("path") or os.path.join(tempfile.gettempdir(), f"esplender_mcp_{angle}.png")
    target_obj = bpy.data.objects.get(params["object"]) if params.get("object") else None

    sc = bpy.context.scene
    old_cam = sc.camera
    old_rx, old_ry = sc.render.resolution_x, sc.render.resolution_y
    old_eng = sc.render.engine
    old_fp = sc.render.filepath

    temp_cam = None
    try:
        center = Vector((0, 0, 0.5))
        radius = 3.0
        if target_obj and target_obj.type == "MESH":
            corners = [target_obj.matrix_world @ Vector(c) for c in target_obj.bound_box]
            center = sum(corners, Vector()) / 8.0
            radius = max(0.5, max((c - center).length for c in corners))
        if angle != "camera" or old_cam is None:
            cam_data = bpy.data.cameras.new("_MCP_TempCam")
            temp_cam = bpy.data.objects.new("_MCP_TempCam", cam_data)
            sc.collection.objects.link(temp_cam)
            dist = radius * 2.8
            offsets = {
                "front": Vector((0, -dist, 0)),
                "side": Vector((dist, 0, 0)),
                "top": Vector((0, -0.01, dist)),
                "closeup": Vector((dist * 0.45, -dist * 0.7, dist * 0.25)),
                "three_quarter": Vector((dist * 0.72, -dist * 0.78, dist * 0.45)),
            }
            temp_cam.location = center + offsets.get(angle, offsets["three_quarter"])
            direction = center - temp_cam.location
            temp_cam.rotation_euler = direction.to_track_quat('-Z', 'Y').to_euler()
            sc.camera = temp_cam

        sc.render.engine = engine
        sc.render.resolution_x = width
        sc.render.resolution_y = height
        sc.render.filepath = out_path
        bpy.ops.render.render(write_still=True)
    finally:
        sc.camera = old_cam
        sc.render.resolution_x, sc.render.resolution_y = old_rx, old_ry
        sc.render.engine = old_eng
        sc.render.filepath = old_fp
        if temp_cam:
            cd = temp_cam.data
            bpy.data.objects.remove(temp_cam, do_unlink=True)
            bpy.data.cameras.remove(cd, do_unlink=True)
    return {"path": out_path, "angle": angle, "size": [width, height], "engine": engine}


def _op_qa_check(_params):
    issues = []
    total_verts = 0
    total_tris = 0
    for o in bpy.data.objects:
        if o.type != "MESH":
            continue
        me = o.data
        total_verts += len(me.vertices)
        total_tris += sum(max(1, len(p.vertices) - 2) for p in me.polygons)
        if any(abs(s - 1.0) > 0.01 for s in o.scale):
            issues.append(f"{o.name}: unapplied scale {[round(s, 3) for s in o.scale]}")
        ngons = sum(1 for p in me.polygons if len(p.vertices) > 4)
        if ngons > 0:
            issues.append(f"{o.name}: {ngons} n-gons")
        if len(me.materials) == 0:
            issues.append(f"{o.name}: no material assigned")
    missing_imgs = [img.name for img in bpy.data.images if img.source == 'FILE' and not img.packed_file and not os.path.isfile(bpy.path.abspath(img.filepath))]
    if missing_imgs:
        issues.append(f"Missing external images: {missing_imgs}")
    return {"total_verts": total_verts, "total_tris": total_tris, "issue_count": len(issues), "issues": issues}


def _op_export_asset(params):
    path = str(params["path"])
    preset = str(params.get("preset", "")).lower()
    ext = os.path.splitext(path)[1].lower()
    selected = bool(params.get("selected", False))
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    if ext == ".fbx" or preset in ("unity", "unreal"):
        bpy.ops.export_scene.fbx(
            filepath=path,
            use_selection=selected,
            apply_scale_options='FBX_SCALE_ALL' if preset == "unity" else 'FBX_SCALE_NONE',
            axis_forward='-Z',
            axis_up='Y',
        )
    elif ext in (".glb", ".gltf") or preset in ("godot", "web"):
        bpy.ops.export_scene.gltf(
            filepath=path,
            export_format='GLB' if ext == ".glb" else 'GLTF_SEPARATE',
            use_selection=selected,
        )
    elif ext == ".obj":
        if hasattr(bpy.ops.wm, "obj_export"):
            bpy.ops.wm.obj_export(filepath=path, export_selected_objects=selected)
        else:
            bpy.ops.export_scene.obj(filepath=path, use_selection=selected)
    elif ext == ".stl":
        if hasattr(bpy.ops.wm, "stl_export"):
            bpy.ops.wm.stl_export(filepath=path, export_selected_objects=selected)
        else:
            bpy.ops.export_mesh.stl(filepath=path, use_selection=selected)
    else:
        raise ValueError(f"Unsupported export format: {ext}")
    return {"exported": path, "bytes": os.path.getsize(path)}


def _op_file_op(params):
    action = str(params.get("action", "info")).lower()
    if action == "save":
        bpy.ops.wm.save_mainfile()
        return {"saved": bpy.data.filepath}
    if action == "save_as":
        p = str(params["path"])
        bpy.ops.wm.save_as_mainfile(filepath=p)
        return {"saved_as": p}
    if action == "open":
        p = str(params["path"])
        bpy.ops.wm.open_mainfile(filepath=p)
        return {"opened": p}
    if action == "new":
        bpy.ops.wm.read_homefile(use_empty=bool(params.get("empty", False)))
        return {"new": True}
    if action == "purge_orphans":
        bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)
        return {"purged": True}
    return {"filepath": bpy.data.filepath, "is_dirty": bpy.data.is_dirty}


def _op_exec_python(params):
    code = str(params.get("code", ""))
    buf_out = io.StringIO()
    buf_err = io.StringIO()
    ns = {"bpy": bpy, "bmesh": bmesh, "math": math, "Vector": Vector, "Euler": Euler, "C": bpy.context, "D": bpy.data}
    with redirect_stdout(buf_out), redirect_stderr(buf_err):
        exec(compile(code, "<esplender_mcp>", "exec"), ns)
    try:
        bpy.ops.ed.undo_push(message=str(params.get("label", "esplender-mcp")))
    except Exception:
        pass
    return {"stdout": buf_out.getvalue(), "stderr": buf_err.getvalue()}


_HANDLERS = {
    "blender_ping": _op_ping,
    "scene_overview": _op_scene_overview,
    "create_primitive": _op_create_primitive,
    "transform_object": _op_transform_object,
    "mesh_edit": _op_mesh_edit,
    "manage_modifier": _op_manage_modifier,
    "create_pbr_material": _op_create_pbr_material,
    "assign_material": _op_assign_material,
    "inspect_datablock": _op_inspect_datablock,
    "viewport_capture": _op_viewport_capture,
    "qa_check": _op_qa_check,
    "export_asset": _op_export_asset,
    "file_op": _op_file_op,
    "exec_python": _op_exec_python,
}


def _dispatch(op, params):
    if op == "batch":
        results = []
        for step in params.get("steps", []):
            sub_op = step.get("op") or step.get("name")
            sub_p = step.get("params") or step.get("arguments") or {}
            results.append({"op": sub_op, "result": _dispatch(sub_op, sub_p)})
        return {"results": results}
    fn = _HANDLERS.get(op)
    if fn is None:
        raise ValueError(f"Unknown op: {op}")
    return fn(params or {})


def _process_queue():
    if not _running:
        return None
    try:
        while True:
            req, evt, holder = _cmd_queue.get_nowait()
            try:
                res = _dispatch(req.get("op", ""), req.get("params") or {})
                holder["resp"] = {"ok": True, "result": res}
            except Exception as e:
                holder["resp"] = {"ok": False, "error": f"{type(e).__name__}: {e}", "traceback": traceback.format_exc()}
            finally:
                evt.set()
    except queue.Empty:
        pass
    return 0.05


def _handle_client(conn):
    try:
        conn.settimeout(30.0)
        buf = b""
        while _running:
            chunk = conn.recv(65536)
            if not chunk:
                break
            buf += chunk
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                if not line.strip():
                    continue
                try:
                    req = json.loads(line.decode("utf-8"))
                except Exception as e:
                    conn.sendall((json.dumps({"ok": False, "error": f"Invalid JSON: {e}"}) + "\n").encode("utf-8"))
                    continue
                evt = threading.Event()
                holder = {}
                _cmd_queue.put((req, evt, holder))
                evt.wait(timeout=120.0)
                resp = holder.get("resp") or {"ok": False, "error": "Timed out waiting for Blender main thread"}
                conn.sendall((json.dumps(resp) + "\n").encode("utf-8"))
    except Exception:
        pass
    finally:
        try:
            conn.close()
        except Exception:
            pass


def _accept_loop():
    global _running
    while _running and _server_sock is not None:
        try:
            conn, _ = _server_sock.accept()
            t = threading.Thread(target=_handle_client, args=(conn,), daemon=True)
            t.start()
        except OSError:
            break


def start_bridge():
    global _server_sock, _server_thread, _running, _timer_registered
    if _running:
        return True
    try:
        s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind((HOST, PORT))
        s.listen(8)
        _server_sock = s
        _running = True
        _server_thread = threading.Thread(target=_accept_loop, daemon=True)
        _server_thread.start()
        if not bpy.app.timers.is_registered(_process_queue):
            bpy.app.timers.register(_process_queue, persistent=True)
            _timer_registered = True
        print(f"[esplender-mcp] Bridge listening on {HOST}:{PORT}")
        return True
    except Exception as e:
        print(f"[esplender-mcp] Failed starting bridge on {HOST}:{PORT}: {e}")
        _running = False
        return False


def stop_bridge():
    global _server_sock, _running
    _running = False
    if _server_sock is not None:
        try:
            _server_sock.close()
        except Exception:
            pass
        _server_sock = None
    print("[esplender-mcp] Bridge stopped.")


class ESPLENDER_MCP_OT_start(bpy.types.Operator):
    bl_idname = "esplender_mcp.start"
    bl_label = "Start MCP Bridge"

    def execute(self, context):
        ok = start_bridge()
        self.report({'INFO'} if ok else {'ERROR'}, f"MCP {'started' if ok else 'failed'} on {HOST}:{PORT}")
        return {'FINISHED'}


class ESPLENDER_MCP_OT_stop(bpy.types.Operator):
    bl_idname = "esplender_mcp.stop"
    bl_label = "Stop MCP Bridge"

    def execute(self, context):
        stop_bridge()
        self.report({'INFO'}, "MCP Bridge stopped")
        return {'FINISHED'}


_CLASSES = (ESPLENDER_MCP_OT_start, ESPLENDER_MCP_OT_stop)


@bpy.app.handlers.persistent
def _on_load_post(_dummy):
    if not bpy.app.background:
        if not _running:
            start_bridge()
        elif not bpy.app.timers.is_registered(_process_queue):
            bpy.app.timers.register(_process_queue, persistent=True)


def register():
    for cls in _CLASSES:
        bpy.utils.register_class(cls)
    # Auto-start directly in interactive GUI sessions (avoid grabbing port 9877 in background batch runs!)
    if not bpy.app.background:
        start_bridge()
        if _on_load_post not in bpy.app.handlers.load_post:
            bpy.app.handlers.load_post.append(_on_load_post)


def unregister():
    if _on_load_post in bpy.app.handlers.load_post:
        bpy.app.handlers.load_post.remove(_on_load_post)
    stop_bridge()
    for cls in reversed(_CLASSES):
        bpy.utils.unregister_class(cls)
