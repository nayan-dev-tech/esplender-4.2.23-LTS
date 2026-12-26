// esplender-mcp — 100% Pure Rust (Zero External Crates) MCP Server for Blender 3.6 LTS & 4.2 LTS.
// Implements Model Context Protocol (stdio JSON-RPC 2.0) and forwards typed 3D modeling commands
// over loopback TCP (127.0.0.1:9877) to esplender_mcp_bridge.py inside Blender.

mod json;

use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use json::Json;

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 9877;
const BRIDGE_PY: &str = include_str!("../blender_addon/esplender_mcp_bridge.py");

struct BridgeClient {
    host: String,
    port: u16,
    conn: Option<(BufReader<TcpStream>, TcpStream)>,
    read_buf: String,
}

impl BridgeClient {
    fn new(host: String, port: u16) -> Self {
        Self {
            host,
            port,
            conn: None,
            read_buf: String::with_capacity(4096),
        }
    }

    fn connect(&mut self) -> Result<(), String> {
        let addr = format!("{}:{}", self.host, self.port);
        let stream = TcpStream::connect(&addr).map_err(|e| {
            format!(
                "Cannot connect to Blender bridge at {addr} ({e}). Open esplender 3.6.23 LTS (or click Start MCP Bridge in N -> esplender)."
            )
        })?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
        let writer = stream
            .try_clone()
            .map_err(|e| format!("Socket clone failed: {e}"))?;
        let reader = BufReader::with_capacity(65536, stream);
        self.conn = Some((reader, writer));
        Ok(())
    }

    fn send_raw(&mut self, op: &str, params: Json) -> Result<String, String> {
        let payload = Json::obj(vec![("op", Json::s(op)), ("params", params)]).stringify() + "\n";
        for attempt in 0..2 {
            if self.conn.is_none() {
                self.connect()?;
            }
            let (reader, writer) = self.conn.as_mut().unwrap();
            if writer.write_all(payload.as_bytes()).is_err() || writer.flush().is_err() {
                self.conn = None;
                if attempt == 0 {
                    continue;
                }
                return Err("Write to Blender bridge failed.".into());
            }
            self.read_buf.clear();
            match reader.read_line(&mut self.read_buf) {
                Ok(0) => {
                    self.conn = None;
                    if attempt == 0 {
                        continue;
                    }
                    return Err("Blender bridge closed connection.".into());
                }
                Ok(_) => return Ok(self.read_buf.trim().to_string()),
                Err(e) => {
                    self.conn = None;
                    if attempt == 0
                        && matches!(
                            e.kind(),
                            io::ErrorKind::ConnectionReset
                                | io::ErrorKind::ConnectionAborted
                                | io::ErrorKind::BrokenPipe
                        )
                    {
                        continue;
                    }
                    return Err(format!("Read failed: {e}"));
                }
            }
        }
        Err("Failed communicating with Blender bridge.".into())
    }
}

fn response_is_error(raw: &str) -> bool {
    let trimmed = raw.trim_start();
    trimmed.contains("\"ok\":false") || trimmed.contains("\"ok\": false")
}

fn bridge_addr() -> (String, u16) {
    let mut host = env::var("ESPLENDER_MCP_HOST").unwrap_or_else(|_| DEFAULT_HOST.to_string());
    let mut port = env::var("ESPLENDER_MCP_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_PORT);
    let args: Vec<String> = env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--host" if i + 1 < args.len() => {
                i += 1;
                host = args[i].clone();
            }
            "--port" if i + 1 < args.len() => {
                i += 1;
                if let Ok(p) = args[i].parse() {
                    port = p;
                }
            }
            _ => {}
        }
        i += 1;
    }
    (host, port)
}

fn tool_def(name: &str, desc: &str, props: Vec<(&str, Json)>, required: Vec<&str>) -> Json {
    Json::obj(vec![
        ("name", Json::s(name)),
        ("description", Json::s(desc)),
        (
            "inputSchema",
            Json::obj(vec![
                ("type", Json::s("object")),
                ("properties", Json::obj(props)),
                (
                    "required",
                    Json::Array(required.into_iter().map(Json::s).collect()),
                ),
            ]),
        ),
    ])
}

fn t_str(desc: &str) -> Json {
    Json::obj(vec![("type", Json::s("string")), ("description", Json::s(desc))])
}
fn t_num(desc: &str) -> Json {
    Json::obj(vec![("type", Json::s("number")), ("description", Json::s(desc))])
}
fn t_bool(desc: &str) -> Json {
    Json::obj(vec![("type", Json::s("boolean")), ("description", Json::s(desc))])
}
fn t_arr_num(desc: &str) -> Json {
    Json::obj(vec![
        ("type", Json::s("array")),
        ("description", Json::s(desc)),
        ("items", Json::obj(vec![("type", Json::s("number"))])),
    ])
}
fn t_arr_str(desc: &str) -> Json {
    Json::obj(vec![
        ("type", Json::s("array")),
        ("description", Json::s(desc)),
        ("items", Json::obj(vec![("type", Json::s("string"))])),
    ])
}
fn t_arr_obj(desc: &str) -> Json {
    Json::obj(vec![
        ("type", Json::s("array")),
        ("description", Json::s(desc)),
        ("items", Json::obj(vec![("type", Json::s("object"))])),
    ])
}
fn t_obj(desc: &str) -> Json {
    Json::obj(vec![("type", Json::s("object")), ("description", Json::s(desc))])
}

fn tools_list() -> Json {
    Json::Array(vec![
        tool_def("blender_ping", "Check Blender connection, version (3.6/4.2 LTS), GPU renderer, active file, and scene counts.", vec![], vec![]),
        tool_def("scene_overview", "List scene collections, materials, and objects with location, dimensions, verts/faces, modifiers, and materials.", vec![("limit", t_num("Max objects (default 100)"))], vec![]),
        tool_def("create_primitive", "Create a mesh primitive, text, camera, or light.", vec![
            ("kind", t_str("cube|uv_sphere|ico_sphere|cylinder|cone|torus|plane|grid|monkey|text|camera|light")),
            ("name", t_str("Optional object name")),
            ("location", t_arr_num("[x, y, z]")),
            ("rotation_deg", t_arr_num("[rx, ry, rz] in degrees")),
            ("scale", t_arr_num("[sx, sy, sz]")),
            ("size", t_num("Size/diameter")),
            ("segments", t_num("Segment count")),
            ("smooth", t_bool("Apply smooth shading")),
            ("collection", t_str("Target collection name")),
            ("text", t_str("Text content for kind=text")),
            ("light_type", t_str("AREA|POINT|SUN|SPOT")),
            ("energy", t_num("Light energy")),
            ("lens", t_num("Camera lens mm")),
        ], vec!["kind"]),
        tool_def("transform_object", "Set loc/rot/scale/visibility, or rename/duplicate/parent/delete/apply_transforms/origin_to_geometry.", vec![
            ("object", t_str("Object name")),
            ("action", t_str("set|rename|duplicate|parent|delete|apply_transforms|origin_to_geometry")),
            ("location", t_arr_num("[x, y, z]")),
            ("rotation_deg", t_arr_num("[rx, ry, rz]")),
            ("scale", t_arr_num("[sx, sy, sz]")),
            ("new_name", t_str("For rename/duplicate")),
            ("parent", t_str("Parent object name")),
            ("hide_viewport", t_bool("Hide in viewport")),
            ("hide_render", t_bool("Hide in render")),
        ], vec!["object"]),
        tool_def("mesh_edit", "Edit mesh geometry: bevel, extrude_faces, inset_faces, shade_smooth, shade_flat, triangulate, recalc_normals, merge_by_distance, boolean, join.", vec![
            ("object", t_str("Target mesh object")),
            ("action", t_str("bevel|extrude_faces|inset_faces|shade_smooth|shade_flat|triangulate|recalc_normals|merge_by_distance|boolean|join")),
            ("offset", t_num("Bevel offset")),
            ("segments", t_num("Bevel segments")),
            ("distance", t_num("Extrude or merge distance")),
            ("thickness", t_num("Inset thickness")),
            ("depth", t_num("Inset depth")),
            ("other", t_str("Other object for boolean")),
            ("operation", t_str("DIFFERENCE|UNION|INTERSECT")),
            ("others", t_arr_str("Object names to join")),
        ], vec!["object", "action"]),
        tool_def("manage_modifier", "Add, configure, apply, or remove modifiers (SUBSURF, BEVEL, MIRROR, SOLIDIFY, ARRAY, BOOLEAN, WEIGHTED_NORMAL, DECIMATE, etc.).", vec![
            ("object", t_str("Target object")),
            ("action", t_str("add|set|apply|remove")),
            ("type", t_str("Modifier type for add")),
            ("name", t_str("Modifier name")),
            ("settings", t_obj("Key-value modifier properties")),
        ], vec!["object", "action"]),
        tool_def("create_pbr_material", "Create a realistic PBR material with procedural albedo/roughness variation & micro bump (auto-adapts Blender 3.6 v1 & 4.2 v2 sockets!).", vec![
            ("name", t_str("Material name")),
            ("base_color", t_arr_num("[r, g, b] or [r, g, b, a] linear 0-1")),
            ("metallic", t_num("0-1")),
            ("roughness", t_num("0-1")),
            ("variation", t_num("Procedural breakup strength 0-1 (default 0.18)")),
            ("bump_strength", t_num("Micro-surface bump 0-1 (default 0.12)")),
            ("noise_scale", t_num("Procedural noise scale (default 14)")),
            ("subsurface", t_num("Subsurface weight 0-1")),
            ("coat", t_num("Coat/clearcoat weight 0-1")),
            ("emission_color", t_arr_num("[r, g, b]")),
            ("emission_strength", t_num("Emission strength")),
            ("assign_to", t_str("Optional object name to assign")),
        ], vec!["name"]),
        tool_def("assign_material", "Assign an existing material to an object slot.", vec![
            ("object", t_str("Object name")),
            ("material", t_str("Material name")),
            ("slot", t_num("Slot index (default 0)")),
        ], vec!["object", "material"]),
        tool_def("inspect_datablock", "Inspect properties of scene or datablock (e.g., object:Cube, material:Mat, camera:Camera).", vec![
            ("target", t_str("scene or kind:Name")),
        ], vec!["target"]),
        tool_def("viewport_capture", "Render a fast preview PNG (three_quarter, front, side, top, closeup, camera) so vision AI can visually verify geometry and shading.", vec![
            ("angle", t_str("three_quarter|front|side|top|closeup|camera")),
            ("object", t_str("Optional object to frame")),
            ("width", t_num("Width px (default 640)")),
            ("height", t_num("Height px (default 360)")),
            ("engine", t_str("BLENDER_WORKBENCH|BLENDER_EEVEE|BLENDER_EEVEE_NEXT|CYCLES")),
            ("path", t_str("Optional output PNG path")),
        ], vec![]),
        tool_def("qa_check", "Audit mesh polycount, unapplied scale, n-gons, missing materials, and missing image textures.", vec![], vec![]),
        tool_def("export_asset", "Export scene/selection to FBX, GLB, GLTF, OBJ, or STL with game-engine presets (unity, unreal, godot, web).", vec![
            ("path", t_str("Output file path")),
            ("preset", t_str("unity|unreal|godot|web")),
            ("selected", t_bool("Export selected only")),
        ], vec!["path"]),
        tool_def("file_op", "Save, save_as, open, create new scene, or purge unused orphan datablocks.", vec![
            ("action", t_str("info|save|save_as|open|new|purge_orphans")),
            ("path", t_str("File path for open/save_as")),
            ("empty", t_bool("Empty scene for new")),
        ], vec!["action"]),
        tool_def("exec_python", "Execute arbitrary Blender Python (bpy/bmesh) with stdout/stderr capture, undo step, and traceback on error.", vec![
            ("code", t_str("Python source code")),
            ("label", t_str("Undo label")),
        ], vec!["code"]),
        tool_def("batch", "Run multiple tool calls in a single TCP round-trip.", vec![
            ("steps", t_arr_obj("Array of {op, params} objects")),
        ], vec!["steps"]),
    ])
}

fn write_json_line(stdout: &mut io::Stdout, val: &Json) {
    let line = val.stringify() + "\n";
    let _ = stdout.write_all(line.as_bytes());
    let _ = stdout.flush();
}

fn handle_rpc(client: &mut BridgeClient, req: &Json) -> Option<Json> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = req.get("params");

    // Notifications have no id -> no reply
    if id.is_none() || method.starts_with("notifications/") {
        return None;
    }
    let id_val = id.unwrap();

    let result = match method {
        "initialize" => Ok(Json::obj(vec![
            ("protocolVersion", Json::s("2024-11-05")),
            (
                "capabilities",
                Json::obj(vec![("tools", Json::obj(vec![]))]),
            ),
            (
                "serverInfo",
                Json::obj(vec![
                    ("name", Json::s("esplender-mcp")),
                    ("version", Json::s("1.2.0")),
                ]),
            ),
        ])),
        "ping" => Ok(Json::obj(vec![])),
        "tools/list" => Ok(Json::obj(vec![("tools", tools_list())])),
        "tools/call" => {
            let tname = params
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str())
                .unwrap_or("");
            let targs = params
                .and_then(|p| p.get("arguments"))
                .cloned()
                .unwrap_or_else(|| Json::obj(vec![]));
            match client.send_raw(tname, targs) {
                Ok(raw_resp) => {
                    let is_err = response_is_error(&raw_resp);
                    Ok(Json::obj(vec![
                        (
                            "content",
                            Json::Array(vec![Json::obj(vec![
                                ("type", Json::s("text")),
                                ("text", Json::s(&raw_resp)),
                            ])]),
                        ),
                        ("isError", Json::Bool(is_err)),
                    ]))
                }
                Err(e) => Ok(Json::obj(vec![
                    (
                        "content",
                        Json::Array(vec![Json::obj(vec![
                            ("type", Json::s("text")),
                            ("text", Json::s(&e)),
                        ])]),
                    ),
                    ("isError", Json::Bool(true)),
                ])),
            }
        }
        other => Err((-32601, format!("Method not found: {other}"))),
    };

    Some(match result {
        Ok(res) => Json::obj(vec![
            ("jsonrpc", Json::s("2.0")),
            ("id", id_val),
            ("result", res),
        ]),
        Err((code, msg)) => Json::obj(vec![
            ("jsonrpc", Json::s("2.0")),
            ("id", id_val),
            (
                "error",
                Json::obj(vec![
                    ("code", Json::Number(code as f64)),
                    ("message", Json::s(&msg)),
                ]),
            ),
        ]),
    })
}

fn install_bridge(target_dir: Option<PathBuf>) -> Result<(), String> {
    let dir = match target_dir {
        Some(d) => d,
        None => {
            let local = env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA not set")?;
            PathBuf::from(local)
                .join("esplender-3.6.23-LTS")
                .join("runtime")
                .join("scripts")
                .join("startup")
        }
    };
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating {}: {e}", dir.display()))?;
    let out = dir.join("esplender_mcp_bridge.py");
    fs::write(&out, BRIDGE_PY).map_err(|e| format!("Failed writing bridge: {e}"))?;
    println!("[esplender-mcp] Installed bridge -> {}", out.display());
    if let Ok(exe_path) = env::current_exe() {
        if let Some(parent) = exe_path.parent() {
            let dll_src = parent.join("esplender_mcp_core.dll");
            if dll_src.is_file() {
                let dll_dst = dir.join("esplender_mcp_core.dll");
                let _ = fs::copy(&dll_src, &dll_dst);
                println!("[esplender-mcp] Installed Rust core DLL -> {}", dll_dst.display());
            }
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (host, port) = bridge_addr();
    let mut client = BridgeClient::new(host.clone(), port);

    if let Some(first) = args.first().map(|s| s.as_str()) {
        match first {
            "--help" | "-h" => {
                println!("esplender-mcp 1.2.0 — Pure Rust MCP Server + Native Rust Core for Blender 3.6 & 4.2 LTS");
                println!("USAGE:");
                println!("  esplender-mcp [--host 127.0.0.1] [--port 9877]   Run stdio MCP server (keep-alive)");
                println!("  esplender-mcp ping                               Check live Blender bridge");
                println!("  esplender-mcp bench [--count 20]                 Measure persistent round-trip latency");
                println!("  esplender-mcp install [--dir <startup_dir>]      Install bridge + Rust core DLL");
                return;
            }
            "ping" => match client.send_raw("blender_ping", Json::obj(vec![])) {
                Ok(r) => {
                    println!("{r}");
                    return;
                }
                Err(e) => {
                    eprintln!("[esplender-mcp][ERROR] {e}");
                    std::process::exit(1);
                }
            },
            "bench" => {
                let mut count: usize = 20;
                if let Some(pos) = args.iter().position(|a| a == "--count") {
                    if let Some(n) = args.get(pos + 1).and_then(|s| s.parse::<usize>().ok()) {
                        count = n.max(1);
                    }
                }
                // Warm up connection once
                if let Err(e) = client.send_raw("blender_ping", Json::obj(vec![])) {
                    eprintln!("[esplender-mcp][ERROR] {e}");
                    std::process::exit(1);
                }
                let mut min_ms = f64::MAX;
                let mut max_ms = 0.0_f64;
                let mut sum_ms = 0.0_f64;
                let t_all = Instant::now();
                for _ in 0..count {
                    let t0 = Instant::now();
                    if let Err(e) = client.send_raw("blender_ping", Json::obj(vec![])) {
                        eprintln!("[esplender-mcp][ERROR] {e}");
                        std::process::exit(1);
                    }
                    let ms = t0.elapsed().as_secs_f64() * 1000.0;
                    min_ms = min_ms.min(ms);
                    max_ms = max_ms.max(ms);
                    sum_ms += ms;
                }
                let total_ms = t_all.elapsed().as_secs_f64() * 1000.0;
                println!(
                    "bench count={count} min={min_ms:.2}ms avg={:.2}ms max={max_ms:.2}ms total={total_ms:.2}ms ops_per_sec={:.1}",
                    sum_ms / count as f64,
                    count as f64 / (total_ms / 1000.0)
                );
                return;
            }
            "install" => {
                let mut custom = None;
                if let Some(pos) = args.iter().position(|a| a == "--dir") {
                    if pos + 1 < args.len() {
                        custom = Some(PathBuf::from(&args[pos + 1]));
                    }
                }
                if let Err(e) = install_bridge(custom) {
                    eprintln!("[esplender-mcp][ERROR] {e}");
                    std::process::exit(1);
                }
                return;
            }
            _ => {}
        }
    }

    // Standard MCP stdio loop (newline-delimited JSON-RPC 2.0, persistent TCP_NODELAY keep-alive)
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req = match json::parse(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = Json::obj(vec![
                    ("jsonrpc", Json::s("2.0")),
                    ("id", Json::Null),
                    (
                        "error",
                        Json::obj(vec![
                            ("code", Json::Number(-32700.0)),
                            ("message", Json::s(&format!("Parse error: {e}"))),
                        ]),
                    ),
                ]);
                write_json_line(&mut stdout, &err);
                continue;
            }
        };
        if let Some(resp) = handle_rpc(&mut client, &req) {
            write_json_line(&mut stdout, &resp);
        }
    }
}
