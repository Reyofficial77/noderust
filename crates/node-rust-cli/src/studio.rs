//! Zero-dependency HTTP server for **Node Rust 3D Studio** (`http://127.0.0.1:7070`).

use node_script::run_source;
use nodest_format::{
    convert_asset, deform_mesh, sample_clip_pose, BonePose, NodestDocument,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

const STUDIO_HTML: &str = include_str!("studio.html");
const NODE_RUST_SVG: &str = include_str!("../../../assets/node-rust.svg");
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn serve(host: &str, port: u16, workspace: PathBuf) -> Result<(), String> {
    let addr = format!("{host}:{port}");
    let listener = TcpListener::bind(&addr)
        .map_err(|e| format!("Failed to bind Node Rust Studio on {addr}: {e}"))?;
    let ws = Arc::new(std::fs::canonicalize(&workspace).unwrap_or(workspace));
    println!("Node Rust 3D Studio running at http://{addr}");
    println!("Workspace: {}", ws.display());

    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let ws_clone = Arc::clone(&ws);
        thread::spawn(move || {
            let _ = handle_connection(stream, &ws_clone);
        });
    }
    Ok(())
}

fn handle_connection(mut stream: TcpStream, workspace: &Path) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let mut header_end: Option<usize> = None;
    let mut content_length = 0usize;

    loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if header_end.is_none() {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let end = pos + 4;
                header_end = Some(end);
                let head_str = String::from_utf8_lossy(&buf[..pos]);
                for line in head_str.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            content_length = v.trim().parse().unwrap_or(0);
                        }
                    }
                }
            }
        }
        if let Some(end) = header_end {
            if buf.len() >= end + content_length {
                break;
            }
        }
        if buf.len() > 8 * 1024 * 1024 {
            break;
        }
    }

    let Some(end) = header_end else {
        return Ok(());
    };
    let head = String::from_utf8_lossy(&buf[..end]).to_string();
    let body = &buf[end..buf.len().min(end + content_length)];
    let first_line = head.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/").split('?').next().unwrap_or("/");

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            write_response(&mut stream, "200 OK", "text/html; charset=utf-8", STUDIO_HTML.as_bytes())
        }
        ("GET", "/assets/node-rust.svg") => {
            write_response(&mut stream, "200 OK", "image/svg+xml; charset=utf-8", NODE_RUST_SVG.as_bytes())
        }
        ("GET", "/api/health") => {
            let payload = json!({
                "ok": true,
                "engine": "node-rust",
                "version": VERSION,
                "pid": std::process::id(),
            });
            write_json(&mut stream, "200 OK", &payload)
        }
        ("POST", "/api/shutdown") => {
            let res = write_json(&mut stream, "200 OK", &json!({ "ok": true }));
            thread::spawn(|| {
                thread::sleep(std::time::Duration::from_millis(50));
                std::process::exit(0);
            });
            res
        }
        ("GET", "/api/files") => {
            let files = list_workspace_files(workspace);
            write_json(&mut stream, "200 OK", &json!({ "ok": true, "files": files, "workspace": workspace }))
        }
        ("POST", "/api/run") => {
            let req: Value = serde_json::from_slice(body).unwrap_or_default();
            let source = req["code"].as_str().unwrap_or("");
            let save = req["save"].as_bool().unwrap_or(false);
            match run_source(source, workspace, save) {
                Ok(out) => write_json(
                    &mut stream,
                    "200 OK",
                    &json!({
                        "ok": true,
                        "document": out.document,
                        "logs": out.logs,
                        "exported": out.exported_files,
                    }),
                ),
                Err(e) => write_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": e })),
            }
        }
        ("POST", "/api/import") => {
            let req: Value = serde_json::from_slice(body).unwrap_or_default();
            let src_raw = req["source"].as_str().unwrap_or("");
            let from_fmt = req["from"].as_str().unwrap_or("auto");
            let target_raw = req["target"].as_str().unwrap_or("out/imported.nodest");
            let src_path = if Path::new(src_raw).is_absolute() {
                PathBuf::from(src_raw)
            } else {
                workspace.join(src_raw)
            };
            let target_path = if Path::new(target_raw).is_absolute() {
                PathBuf::from(target_raw)
            } else {
                workspace.join(target_raw)
            };
            match convert_asset(&src_path, from_fmt, &target_path) {
                Ok(doc) => write_json(
                    &mut stream,
                    "200 OK",
                    &json!({
                        "ok": true,
                        "document": doc,
                        "target": target_path,
                    }),
                ),
                Err(e) => write_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": e })),
            }
        }
        ("POST", "/api/pose") => {
            let req: Value = serde_json::from_slice(body).unwrap_or_default();
            let doc_res: Result<NodestDocument, _> = serde_json::from_value(req["document"].clone());
            let Ok(doc) = doc_res else {
                return write_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": "Invalid document JSON" }));
            };
            let mesh = doc.to_mesh();
            let Some(rig) = doc.rigs.first() else {
                return write_json(&mut stream, "200 OK", &json!({ "ok": true, "meshes": mesh.parts }));
            };
            let mut pose: HashMap<String, BonePose> = HashMap::new();
            if let Some(clip_name) = req["clip"].as_str() {
                let time = req["time"].as_f64().unwrap_or(0.0) as f32;
                if let Some(clip) = doc.animations.iter().find(|c| c.name == clip_name) {
                    pose = sample_clip_pose(clip, time);
                }
            }
            if let Some(overrides) = req["overrides"].as_object() {
                for (bone, rot_val) in overrides {
                    if let Some(arr) = rot_val.as_array() {
                        if arr.len() >= 3 {
                            pose.insert(
                                bone.clone(),
                                BonePose {
                                    position: None,
                                    rotation: Some([
                                        arr[0].as_f64().unwrap_or(0.0) as f32,
                                        arr[1].as_f64().unwrap_or(0.0) as f32,
                                        arr[2].as_f64().unwrap_or(0.0) as f32,
                                    ]),
                                    scale: None,
                                },
                            );
                        }
                    }
                }
            }
            let deformed = deform_mesh(&mesh, rig, &pose);
            write_json(&mut stream, "200 OK", &json!({ "ok": true, "meshes": deformed.parts }))
        }
        ("POST", "/api/simulate") => {
            let req: Value = serde_json::from_slice(body).unwrap_or_default();
            let mut doc: NodestDocument = match serde_json::from_value(req["document"].clone()) {
                Ok(d) => d,
                Err(_) => return write_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": "Invalid document JSON" })),
            };
            let dt = req["dt"].as_f64().unwrap_or(1.0 / 60.0) as f32;
            let steps = req["steps"].as_u64().unwrap_or(1).min(240);
            if let Some(ref mut w) = doc.world {
                for _ in 0..steps {
                    w.step_physics(dt);
                }
            }
            write_json(&mut stream, "200 OK", &json!({ "ok": true, "document": doc }))
        }
        _ => write_json(&mut stream, "404 Not Found", &json!({ "ok": false, "error": "Not found" })),
    }
}

fn list_workspace_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let allowed = ["ns", "nodest", "node", "obj", "glb", "gltf", "stl", "ply", "off"];
    fn walk(dir: &Path, root: &Path, allowed: &[&str], out: &mut Vec<String>, depth: usize) {
        if depth > 3 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            if p.is_dir() {
                walk(&p, root, allowed, out, depth + 1);
            } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                if allowed.contains(&ext.to_ascii_lowercase().as_str()) {
                    if let Ok(rel) = p.strip_prefix(root) {
                        out.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
    }
    walk(root, root, &allowed, &mut out, 0);
    out.sort();
    out
}

fn write_json(stream: &mut TcpStream, status: &str, value: &Value) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    write_response(stream, status, "application/json; charset=utf-8", &bytes)
}

fn write_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}
