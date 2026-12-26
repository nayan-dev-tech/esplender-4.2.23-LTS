// esplender_mcp_core — 100% Pure Rust (Zero External Crates) Native Bridge Core DLL.
// Runs ALL TCP networking (TCP_NODELAY, persistent keep-alive), framing, request queuing,
// client tracking, state machine, op stats, and Condvar synchronization outside Python's GIL.
// Blender loads this DLL via ctypes and only executes the thin bpy main-thread dispatch!

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

const CORE_VERSION: u32 = 10200; // 1.2.0
const CONNECTED_HOLD_SECS: f64 = 60.0;
const REQ_TIMEOUT: Duration = Duration::from_secs(120);

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(u_period: u32) -> u32;
    fn timeEndPeriod(u_period: u32) -> u32;
}

#[cfg(windows)]
fn set_high_res_timer(on: bool) {
    unsafe {
        if on {
            let _ = timeBeginPeriod(1);
        } else {
            let _ = timeEndPeriod(1);
        }
    }
}

#[cfg(not(windows))]
fn set_high_res_timer(_on: bool) {}

struct PendingReq {
    id: u64,
    op: String,
    raw_json: String,
}

struct SharedState {
    host: String,
    port: u16,
    running: AtomicBool,
    active_clients: AtomicU32,
    request_count: AtomicU64,
    next_id: AtomicU64,
    next_client_id: AtomicU64,
    ui_dirty: AtomicBool,
    last_drawn_connected: AtomicBool,
    meta: Mutex<Meta>,
    queue: Mutex<VecDeque<PendingReq>>,
    waiters: Mutex<HashMap<u64, Arc<(Mutex<Option<String>>, Condvar)>>>,
    clients: Mutex<HashMap<u64, TcpStream>>,
}

struct Meta {
    last_client_time: Option<Instant>,
    last_op: String,
    listener_addr: Option<String>,
}

impl SharedState {
    fn new() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 9877,
            running: AtomicBool::new(false),
            active_clients: AtomicU32::new(0),
            request_count: AtomicU64::new(0),
            next_id: AtomicU64::new(1),
            next_client_id: AtomicU64::new(1),
            ui_dirty: AtomicBool::new(false),
            last_drawn_connected: AtomicBool::new(false),
            meta: Mutex::new(Meta {
                last_client_time: None,
                last_op: String::new(),
                listener_addr: None,
            }),
            queue: Mutex::new(VecDeque::new()),
            waiters: Mutex::new(HashMap::new()),
            clients: Mutex::new(HashMap::new()),
        }
    }

    fn is_connected(&self) -> bool {
        if !self.running.load(Ordering::Acquire) {
            return false;
        }
        if self.active_clients.load(Ordering::Acquire) > 0 {
            return true;
        }
        if let Ok(m) = self.meta.lock() {
            if let Some(t) = m.last_client_time {
                return t.elapsed().as_secs_f64() < CONNECTED_HOLD_SECS;
            }
        }
        false
    }

    fn mark_dirty(&self) {
        self.ui_dirty.store(true, Ordering::Release);
    }
}

struct CoreHolder {
    state: Option<Arc<SharedState>>,
    listener_local: Option<String>,
}

static CORE: OnceLock<Mutex<CoreHolder>> = OnceLock::new();

fn core_mutex() -> &'static Mutex<CoreHolder> {
    CORE.get_or_init(|| {
        Mutex::new(CoreHolder {
            state: None,
            listener_local: None,
        })
    })
}

fn extract_op_fast(line: &str) -> String {
    // Fast allocation-light lookup for `"op":"..."` without building a full JSON DOM.
    let bytes = line.as_bytes();
    let needle = b"\"op\"";
    let mut i = 0;
    while i + needle.len() < bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let mut j = i + needle.len();
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b':' {
                j += 1;
                while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'"' {
                    j += 1;
                    let start = j;
                    while j < bytes.len() && bytes[j] != b'"' {
                        if bytes[j] == b'\\' {
                            j += 1;
                        }
                        j += 1;
                    }
                    if j <= bytes.len() {
                        if let Ok(s) = std::str::from_utf8(&bytes[start..j.min(bytes.len())]) {
                            return s.to_string();
                        }
                    }
                }
            }
        }
        i += 1;
    }
    String::new()
}

fn handle_client(state: Arc<SharedState>, client_id: u64, stream: TcpStream) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(300)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let mut write_stream = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    if let Ok(mut clients) = state.clients.lock() {
        if let Ok(cloned) = stream.try_clone() {
            clients.insert(client_id, cloned);
        }
    }

    state.active_clients.fetch_add(1, Ordering::AcqRel);
    if let Ok(mut m) = state.meta.lock() {
        m.last_client_time = Some(Instant::now());
    }
    state.mark_dirty();

    let mut reader = BufReader::with_capacity(65536, stream);
    let mut line = String::with_capacity(1024);

    while state.running.load(Ordering::Acquire) {
        line.clear();
        let n = match reader.read_line(&mut line) {
            Ok(0) => break, // clean EOF
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::WouldBlock => {
                // Keep-alive idle timeout check; stay open while running.
                if state.running.load(Ordering::Acquire) {
                    continue;
                }
                break;
            }
            Err(_) => break,
        };
        let trimmed = line[..n].trim();
        if trimmed.is_empty() {
            continue;
        }
        if !trimmed.starts_with('{') {
            let _ = write_stream.write_all(b"{\"ok\":false,\"error\":\"Invalid JSON object\"}\n");
            let _ = write_stream.flush();
            continue;
        }

        let op = extract_op_fast(trimmed);
        let id = state.next_id.fetch_add(1, Ordering::Relaxed);
        let slot = Arc::new((Mutex::new(None::<String>), Condvar::new()));

        if let Ok(mut w) = state.waiters.lock() {
            w.insert(id, Arc::clone(&slot));
        }
        if let Ok(mut q) = state.queue.lock() {
            q.push_back(PendingReq {
                id,
                op,
                raw_json: trimmed.to_string(),
            });
        }

        let (lock, cvar) = &*slot;
        let resp = match lock.lock() {
            Ok(mut guard) => {
                let start = Instant::now();
                while guard.is_none() && state.running.load(Ordering::Acquire) {
                    let elapsed = start.elapsed();
                    if elapsed >= REQ_TIMEOUT {
                        break;
                    }
                    let wait_dur = (REQ_TIMEOUT - elapsed).min(Duration::from_millis(250));
                    match cvar.wait_timeout(guard, wait_dur) {
                        Ok((g, _)) => guard = g,
                        Err(e) => {
                            guard = e.into_inner().0;
                            break;
                        }
                    }
                }
                guard.take()
            }
            Err(_) => None,
        };

        if let Ok(mut w) = state.waiters.lock() {
            w.remove(&id);
        }

        let payload = resp.unwrap_or_else(|| {
            if !state.running.load(Ordering::Acquire) {
                "{\"ok\":false,\"error\":\"Bridge disconnected\"}".to_string()
            } else {
                "{\"ok\":false,\"error\":\"Timed out waiting for Blender main thread\"}".to_string()
            }
        });

        if write_stream.write_all(payload.as_bytes()).is_err()
            || write_stream.write_all(b"\n").is_err()
            || write_stream.flush().is_err()
        {
            break;
        }
    }

    if let Ok(mut clients) = state.clients.lock() {
        clients.remove(&client_id);
    }
    let prev = state.active_clients.load(Ordering::Acquire);
    if prev > 0 {
        state.active_clients.fetch_sub(1, Ordering::AcqRel);
    }
    state.mark_dirty();
    let _ = write_stream.shutdown(Shutdown::Both);
}

fn wake_all_waiters(state: &SharedState) {
    if let Ok(mut waiters) = state.waiters.lock() {
        for (_, slot) in waiters.drain() {
            let (lock, cvar) = &*slot;
            if let Ok(mut g) = lock.lock() {
                if g.is_none() {
                    *g = Some("{\"ok\":false,\"error\":\"Bridge disconnected\"}".to_string());
                }
            }
            cvar.notify_all();
        }
    }
}

#[no_mangle]
pub extern "C" fn esplender_core_version() -> u32 {
    CORE_VERSION
}

#[no_mangle]
pub unsafe extern "C" fn esplender_core_start(
    host_ptr: *const u8,
    host_len: usize,
    port: u16,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let host = if !host_ptr.is_null() && host_len > 0 {
            let bytes = slice::from_raw_parts(host_ptr, host_len);
            std::str::from_utf8(bytes).unwrap_or("127.0.0.1").to_string()
        } else {
            "127.0.0.1".to_string()
        };

        let mut holder = match core_mutex().lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        if let Some(ref st) = holder.state {
            if st.running.load(Ordering::Acquire) {
                return 1;
            }
        }

        let addr = format!("{host}:{port}");
        let listener = match TcpListener::bind(&addr) {
            Ok(l) => l,
            Err(_) => return 0,
        };
        let _ = listener.set_nonblocking(true);

        let mut st = SharedState::new();
        st.host = host;
        st.port = port;
        st.running.store(true, Ordering::Release);
        if let Ok(mut m) = st.meta.lock() {
            m.listener_addr = Some(addr.clone());
        }
        let st = Arc::new(st);
        let accept_state = Arc::clone(&st);

        thread::Builder::new()
            .name("esplender-mcp-accept".to_string())
            .spawn(move || {
                while accept_state.running.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let cid = accept_state.next_client_id.fetch_add(1, Ordering::Relaxed);
                            let cst = Arc::clone(&accept_state);
                            let _ = thread::Builder::new()
                                .name(format!("esplender-mcp-c{cid}"))
                                .spawn(move || handle_client(cst, cid, stream));
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => {
                            if !accept_state.running.load(Ordering::Acquire) {
                                break;
                            }
                            thread::sleep(Duration::from_millis(5));
                        }
                    }
                }
            })
            .ok();

        st.mark_dirty();
        set_high_res_timer(true);
        holder.state = Some(st);
        holder.listener_local = Some(addr);
        1
    }))
    .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn esplender_core_stop() -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let state = {
            let mut holder = match core_mutex().lock() {
                Ok(g) => g,
                Err(_) => return 0,
            };
            holder.listener_local = None;
            holder.state.take()
        };

        if let Some(st) = state {
            st.running.store(false, Ordering::Release);
            st.active_clients.store(0, Ordering::Release);
            st.request_count.store(0, Ordering::Release);
            if let Ok(mut m) = st.meta.lock() {
                m.last_client_time = None;
                m.last_op.clear();
            }
            if let Ok(mut q) = st.queue.lock() {
                q.clear();
            }
            if let Ok(mut clients) = st.clients.lock() {
                for (_, stream) in clients.drain() {
                    let _ = stream.shutdown(Shutdown::Both);
                }
            }
            wake_all_waiters(&st);
            st.mark_dirty();
            set_high_res_timer(false);
        }
        1
    }))
    .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn esplender_core_is_running() -> i32 {
    catch_unwind(|| {
        let holder = match core_mutex().lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        match holder.state {
            Some(ref st) if st.running.load(Ordering::Acquire) => 1,
            _ => 0,
        }
    })
    .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn esplender_core_is_connected() -> i32 {
    catch_unwind(|| {
        let holder = match core_mutex().lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        match holder.state {
            Some(ref st) if st.is_connected() => 1,
            _ => 0,
        }
    })
    .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn esplender_core_take_ui_dirty() -> i32 {
    catch_unwind(|| {
        let holder = match core_mutex().lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        let Some(ref st) = holder.state else {
            return 0;
        };
        let mut dirty = st.ui_dirty.swap(false, Ordering::AcqRel);
        let conn_now = st.is_connected();
        let prev = st.last_drawn_connected.swap(conn_now, Ordering::AcqRel);
        if conn_now != prev {
            dirty = true;
        }
        if dirty { 1 } else { 0 }
    })
    .unwrap_or(0)
}

#[no_mangle]
pub unsafe extern "C" fn esplender_core_status(
    host_ptr: *const u8,
    host_len: usize,
    port: u16,
    out_ptr: *mut u8,
    out_cap: usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if out_ptr.is_null() || out_cap == 0 {
            return 0;
        }
        let fallback_host = if !host_ptr.is_null() && host_len > 0 {
            let bytes = slice::from_raw_parts(host_ptr, host_len);
            std::str::from_utf8(bytes).unwrap_or("127.0.0.1")
        } else {
            "127.0.0.1"
        };

        let text = {
            let holder = match core_mutex().lock() {
                Ok(g) => g,
                Err(_) => return 0,
            };
            match holder.state {
                Some(ref st) if st.running.load(Ordering::Acquire) => {
                    let ops = st.request_count.load(Ordering::Acquire);
                    let last_op = st
                        .meta
                        .lock()
                        .map(|m| m.last_op.clone())
                        .unwrap_or_default();
                    if st.is_connected() {
                        let mut detail = format!("{}:{}  ·  {} ops  ·  Rust Core", st.host, st.port, ops);
                        if !last_op.is_empty() {
                            detail.push_str("  ·  ");
                            detail.push_str(&last_op);
                        }
                        format!("CONNECTED\tMCP: Connected\t{detail}")
                    } else {
                        format!(
                            "LISTENING\tMCP: Waiting for AI...\tListening on {}:{} (Rust Core)",
                            st.host, st.port
                        )
                    }
                }
                _ => format!(
                    "OFF\tMCP: Disconnected\tPress Start to listen on {fallback_host}:{port}"
                ),
            }
        };

        let bytes = text.as_bytes();
        let copy_len = bytes.len().min(out_cap);
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_ptr, copy_len);
        copy_len as i32
    }))
    .unwrap_or(0)
}

/// Returns:
///   0 = queue empty
///   1 = popped UTF-8 JSON request into out_buf (sets *out_id, *out_needed)
///   2 = out_buf too small (keeps item queued, sets *out_needed)
#[no_mangle]
pub unsafe extern "C" fn esplender_core_poll_req(
    out_id: *mut u64,
    out_buf: *mut u8,
    out_cap: usize,
    out_needed: *mut usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let st = {
            let holder = match core_mutex().lock() {
                Ok(g) => g,
                Err(_) => return 0,
            };
            match holder.state {
                Some(ref s) if s.running.load(Ordering::Acquire) => Arc::clone(s),
                _ => return 0,
            }
        };

        let mut q = match st.queue.lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        let Some(front) = q.front() else {
            return 0;
        };
        let bytes = front.raw_json.as_bytes();
        if !out_needed.is_null() {
            *out_needed = bytes.len();
        }
        if out_buf.is_null() || out_cap < bytes.len() {
            return 2;
        }
        let req = q.pop_front().unwrap();
        if !out_id.is_null() {
            *out_id = req.id;
        }
        std::ptr::copy_nonoverlapping(req.raw_json.as_bytes().as_ptr(), out_buf, req.raw_json.len());
        if let Ok(mut m) = st.meta.lock() {
            if !req.op.is_empty() {
                m.last_op = req.op;
            }
        }
        1
    }))
    .unwrap_or(0)
}

#[no_mangle]
pub unsafe extern "C" fn esplender_core_complete_req(
    id: u64,
    ok: i32,
    json_ptr: *const u8,
    json_len: usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let st = {
            let holder = match core_mutex().lock() {
                Ok(g) => g,
                Err(_) => return 0,
            };
            match holder.state {
                Some(ref s) => Arc::clone(s),
                None => return 0,
            }
        };

        let payload = if !json_ptr.is_null() && json_len > 0 {
            let bytes = slice::from_raw_parts(json_ptr, json_len);
            String::from_utf8_lossy(bytes).to_string()
        } else {
            "{\"ok\":false,\"error\":\"Empty response\"}".to_string()
        };

        if ok != 0 {
            st.request_count.fetch_add(1, Ordering::Release);
        }
        if let Ok(mut m) = st.meta.lock() {
            m.last_client_time = Some(Instant::now());
        }
        st.mark_dirty();

        let slot = st.waiters.lock().ok().and_then(|w| w.get(&id).cloned());
        if let Some(slot) = slot {
            let (lock, cvar) = &*slot;
            if let Ok(mut g) = lock.lock() {
                *g = Some(payload);
            }
            cvar.notify_all();
            1
        } else {
            0
        }
    }))
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_op_extractor_works() {
        assert_eq!(extract_op_fast(r#"{"op":"blender_ping","params":{}}"#), "blender_ping");
        assert_eq!(extract_op_fast(r#"{"params":{},"op" : "scene_overview"}"#), "scene_overview");
        assert_eq!(extract_op_fast(r#"{"params":{}}"#), "");
    }

    #[test]
    fn core_roundtrip_keep_alive() {
        let host = b"127.0.0.1";
        let port: u16 = 19879;
        unsafe {
            assert_eq!(esplender_core_start(host.as_ptr(), host.len(), port), 1);
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            client.set_nodelay(true).unwrap();

            for i in 0..5 {
                let msg = format!("{{\"op\":\"blender_ping\",\"params\":{{\"n\":{i}}}}}\n");
                client.write_all(msg.as_bytes()).unwrap();
                client.flush().unwrap();

                let mut id = 0u64;
                let mut needed = 0usize;
                let mut buf = vec![0u8; 4096];
                let mut got = 0;
                for _ in 0..200 {
                    got = esplender_core_poll_req(&mut id, buf.as_mut_ptr(), buf.len(), &mut needed);
                    if got == 1 {
                        break;
                    }
                    thread::sleep(Duration::from_millis(1));
                }
                assert_eq!(got, 1);
                let resp = format!("{{\"ok\":true,\"i\":{i}}}");
                assert_eq!(esplender_core_complete_req(id, 1, resp.as_ptr(), resp.len()), 1);

                let mut rdr = BufReader::new(client.try_clone().unwrap());
                let mut line = String::new();
                rdr.read_line(&mut line).unwrap();
                assert_eq!(line.trim(), resp);
            }

            let mut sbuf = vec![0u8; 256];
            let slen = esplender_core_status(host.as_ptr(), host.len(), port, sbuf.as_mut_ptr(), sbuf.len());
            let status = std::str::from_utf8(&sbuf[..slen as usize]).unwrap();
            assert!(status.starts_with("CONNECTED\tMCP: Connected\t"), "status={status}");
            assert!(status.contains("5 ops"), "status={status}");

            assert_eq!(esplender_core_stop(), 1);
            assert_eq!(esplender_core_is_running(), 0);
        }
    }
}
