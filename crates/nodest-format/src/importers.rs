//! Native asset importers (`.obj`, `.glb`, `.gltf`, `.stl`, `.ply`, `.off`, `.nodest`)
//! plus the NodeLang `.node` Python bridge.

use crate::exporters::export_document;
use crate::math::{linear_to_srgb, Vec3};
use crate::mesh::{Mesh, MeshPart};
use crate::NodestDocument;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn normalize_format(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('.')
        .to_ascii_lowercase()
}

pub fn import_asset(source: &Path, from_format: &str) -> Result<NodestDocument, String> {
    if !source.is_file() {
        return Err(format!("Source file not found: '{}'", source.display()));
    }
    let fmt = {
        let n = normalize_format(from_format);
        if n.is_empty() || n == "auto" {
            source
                .extension()
                .and_then(|e| e.to_str())
                .map(normalize_format)
                .unwrap_or_default()
        } else {
            n
        }
    };

    let mut doc = match fmt.as_str() {
        "nodest" | "json" => NodestDocument::load_nodest(source)?,
        "obj" => NodestDocument::from_mesh(load_obj(source)?),
        "stl" => NodestDocument::from_mesh(load_stl(source)?),
        "off" => NodestDocument::from_mesh(load_off(source)?),
        "ply" => NodestDocument::from_mesh(load_ply(source)?),
        "glb" => NodestDocument::from_mesh(load_glb(source)?),
        "gltf" => NodestDocument::from_mesh(load_gltf(source)?),
        "node" | "nodelang" => import_from_nodelang(source)?,
        _ => {
            return Err(format!(
                "Unsupported import format '{fmt}'. Supported: node, obj, glb, gltf, stl, ply, off, nodest"
            ));
        }
    };
    doc.metadata.source_file = Some(source.to_string_lossy().to_string());
    doc.metadata.source_format = Some(fmt);
    Ok(doc)
}

pub fn convert_asset(
    source: &Path,
    from_format: &str,
    target: &Path,
) -> Result<NodestDocument, String> {
    let doc = import_asset(source, from_format)?;
    export_document(&doc, target)?;
    Ok(doc)
}

// ---------------------------------------------------------------------------
// NodeLang (.node) Python bridge
// ---------------------------------------------------------------------------

pub fn find_python_bin() -> Option<String> {
    let candidates = if cfg!(windows) {
        &["python", "python3"][..]
    } else {
        &["python3", "python"][..]
    };
    for bin in candidates {
        if Command::new(bin)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Some((*bin).to_string());
        }
    }
    None
}

pub fn detect_nodelang_dir(hint_source: Option<&Path>) -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("NODELANG_PATH") {
        let p = PathBuf::from(env_dir);
        if p.join("nodelang").is_dir() {
            return Some(p);
        }
    }
    let mut seeds = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        seeds.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            seeds.push(dir.to_path_buf());
        }
    }
    if let Some(src) = hint_source {
        if let Some(dir) = src.parent() {
            seeds.push(dir.to_path_buf());
        }
    }
    for start in seeds {
        let mut cur: Option<&Path> = Some(start.as_path());
        for _ in 0..8 {
            if let Some(d) = cur {
                if d.join("nodelang").join("__init__.py").is_file() {
                    return Some(d.to_path_buf());
                }
                let sib = d.join("node-lang");
                if sib.join("nodelang").join("__init__.py").is_file() {
                    return Some(sib);
                }
                cur = d.parent();
            } else {
                break;
            }
        }
    }
    None
}

fn import_from_nodelang(source: &Path) -> Result<NodestDocument, String> {
    let py = find_python_bin()
        .ok_or_else(|| "Python 3.10+ is required to import .node files from NodeLang.".to_string())?;
    let abs_src = std::fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_glb = std::env::temp_dir().join(format!("noderust_import_{stamp}.glb"));
    let nodelang_dir = detect_nodelang_dir(Some(&abs_src));

    let script = r#"
import sys
from pathlib import Path

src_path = Path(sys.argv[1]).resolve()
out_glb = Path(sys.argv[2]).resolve()
nl_dir = sys.argv[3] if len(sys.argv) > 3 else ""

if nl_dir:
    sys.path.insert(0, nl_dir)

from nodelang import Interpreter, Mesh, export_mesh, run_file

interp = Interpreter(base_dir=src_path.parent, save_exports=False)
result, _ = run_file(src_path, interpreter=interp, base_dir=src_path.parent)
mesh = result if isinstance(result, Mesh) else interp.last_mesh
if mesh is None:
    raise RuntimeError(f"No 3D Mesh produced by {src_path}")
export_mesh(mesh, out_glb, fmt="glb")
"#;

    let mut cmd = Command::new(&py);
    cmd.arg("-c").arg(script).arg(&abs_src).arg(&tmp_glb);
    if let Some(dir) = nodelang_dir {
        cmd.arg(dir);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("Failed to invoke Python NodeLang bridge: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let _ = std::fs::remove_file(&tmp_glb);
        return Err(format!("NodeLang import failed for '{}': {stderr}", source.display()));
    }

    let mesh_res = load_glb(&tmp_glb);
    let _ = std::fs::remove_file(&tmp_glb);
    let mesh = mesh_res?;
    Ok(NodestDocument::from_mesh(mesh))
}

// ---------------------------------------------------------------------------
// Wavefront OBJ (+ optional MTL Kd colors)
// ---------------------------------------------------------------------------

fn load_mtl(path: &Path) -> HashMap<String, Vec3> {
    let mut map = HashMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return map;
    };
    let mut cur: Option<String> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts[0] == "newmtl" && parts.len() >= 2 {
            cur = Some(parts[1..].join(" "));
        } else if parts[0] == "Kd" && parts.len() >= 4 {
            if let (Some(ref name), Ok(r), Ok(g), Ok(b)) = (
                &cur,
                parts[1].parse::<f32>(),
                parts[2].parse::<f32>(),
                parts[3].parse::<f32>(),
            ) {
                map.insert(name.clone(), [r, g, b]);
            }
        }
    }
    map
}

type RawObjPart = (String, Vec<Vec<usize>>, Option<Vec3>);

pub fn load_obj(path: &Path) -> Result<Mesh, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read OBJ '{}': {e}", path.display()))?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("object")
        .to_string();

    let mut all_verts: Vec<Vec3> = Vec::new();
    let mut mats: HashMap<String, Vec3> = HashMap::new();
    let mut parts_raw: Vec<RawObjPart> = Vec::new();
    let mut cur_name = stem.clone();
    let mut cur_color: Option<Vec3> = None;
    let mut cur_faces: Vec<Vec<usize>> = Vec::new();

    let flush = |name: &str,
                 color: Option<Vec3>,
                 faces: &mut Vec<Vec<usize>>,
                 out: &mut Vec<RawObjPart>| {
        if !faces.is_empty() {
            out.push((name.to_string(), std::mem::take(faces), color));
        }
    };

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        match tokens[0] {
            "mtllib" if tokens.len() >= 2 => {
                if let Some(parent) = path.parent() {
                    mats.extend(load_mtl(&parent.join(tokens[1..].join(" "))));
                }
            }
            "usemtl" if tokens.len() >= 2 => {
                let c = mats.get(&tokens[1..].join(" ")).copied();
                if !cur_faces.is_empty() && c != cur_color {
                    flush(&cur_name, cur_color, &mut cur_faces, &mut parts_raw);
                }
                cur_color = c;
            }
            "o" | "g" => {
                flush(&cur_name, cur_color, &mut cur_faces, &mut parts_raw);
                let n = tokens[1..].join(" ");
                cur_name = if n.is_empty() { stem.clone() } else { n };
                cur_color = None;
            }
            "v" if tokens.len() >= 4 => {
                let x = tokens[1].parse::<f32>().map_err(|e| format!("Bad OBJ v: {e}"))?;
                let y = tokens[2].parse::<f32>().map_err(|e| format!("Bad OBJ v: {e}"))?;
                let z = tokens[3].parse::<f32>().map_err(|e| format!("Bad OBJ v: {e}"))?;
                all_verts.push([x, y, z]);
            }
            "f" if tokens.len() >= 4 => {
                let mut face = Vec::with_capacity(tokens.len() - 1);
                for tok in &tokens[1..] {
                    let idx_s = tok.split('/').next().unwrap_or("");
                    if idx_s.is_empty() {
                        continue;
                    }
                    let raw_idx: isize = idx_s
                        .parse()
                        .map_err(|e| format!("Bad OBJ face index '{tok}': {e}"))?;
                    let idx = if raw_idx < 0 {
                        (all_verts.len() as isize + raw_idx) as usize
                    } else {
                        (raw_idx - 1) as usize
                    };
                    if idx >= all_verts.len() {
                        return Err(format!("OBJ vertex index out of range: {tok}"));
                    }
                    face.push(idx);
                }
                if face.len() >= 3 {
                    cur_faces.push(face);
                }
            }
            _ => {}
        }
    }
    flush(&cur_name, cur_color, &mut cur_faces, &mut parts_raw);

    let mut parts = Vec::with_capacity(parts_raw.len());
    for (name, faces, color) in parts_raw {
        let mut remap: HashMap<usize, usize> = HashMap::new();
        let mut local_verts = Vec::new();
        let mut local_faces = Vec::new();
        for f in faces {
            let mut nf = Vec::with_capacity(f.len());
            for g in f {
                let l = *remap.entry(g).or_insert_with(|| {
                    let idx = local_verts.len();
                    local_verts.push(all_verts[g]);
                    idx
                });
                nf.push(l);
            }
            local_faces.push(nf);
        }
        let mut part = MeshPart::new(name, local_verts, local_faces);
        part.color = color;
        parts.push(part);
    }
    Ok(Mesh { parts })
}

// ---------------------------------------------------------------------------
// STL (binary & ASCII), OFF, PLY (ASCII)
// ---------------------------------------------------------------------------

fn read_f32_le(data: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

pub fn load_stl(path: &Path) -> Result<Mesh, String> {
    let data = std::fs::read(path)
        .map_err(|e| format!("Failed to read STL '{}': {e}", path.display()))?;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("stl_mesh")
        .to_string();

    if data.len() >= 84 {
        let tri_count = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
        if 84 + tri_count * 50 == data.len() {
            let mut verts = Vec::with_capacity(tri_count * 3);
            let mut faces = Vec::with_capacity(tri_count);
            for i in 0..tri_count {
                let base = 84 + i * 50 + 12;
                let v0 = [read_f32_le(&data, base), read_f32_le(&data, base + 4), read_f32_le(&data, base + 8)];
                let v1 = [read_f32_le(&data, base + 12), read_f32_le(&data, base + 16), read_f32_le(&data, base + 20)];
                let v2 = [read_f32_le(&data, base + 24), read_f32_le(&data, base + 28), read_f32_le(&data, base + 32)];
                let s = verts.len();
                verts.extend_from_slice(&[v0, v1, v2]);
                faces.push(vec![s, s + 1, s + 2]);
            }
            return Ok(Mesh::from_part(MeshPart::new(name, verts, faces)));
        }
    }

    let text = String::from_utf8_lossy(&data);
    let mut verts = Vec::new();
    let mut faces = Vec::new();
    let mut tri: Vec<Vec3> = Vec::with_capacity(3);
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("vertex") {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 4 {
                if let (Ok(x), Ok(y), Ok(z)) = (p[1].parse(), p[2].parse(), p[3].parse()) {
                    tri.push([x, y, z]);
                    if tri.len() == 3 {
                        let s = verts.len();
                        verts.extend_from_slice(&tri);
                        faces.push(vec![s, s + 1, s + 2]);
                        tri.clear();
                    }
                }
            }
        }
    }
    if faces.is_empty() {
        return Err(format!("No triangles parsed from STL '{}'", path.display()));
    }
    Ok(Mesh::from_part(MeshPart::new(name, verts, faces)))
}

pub fn load_off(path: &Path) -> Result<Mesh, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read OFF '{}': {e}", path.display()))?;
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if lines.is_empty() || !lines[0].starts_with("OFF") {
        return Err(format!("Invalid OFF file '{}'", path.display()));
    }
    let rest = lines[0][3..].trim();
    let (counts, mut cursor) = if !rest.is_empty() {
        (rest.split_whitespace().collect::<Vec<_>>(), 1)
    } else {
        (lines.get(1).ok_or("Missing OFF counts")?.split_whitespace().collect(), 2)
    };
    let n_verts: usize = counts[0].parse().map_err(|e| format!("Bad OFF vert count: {e}"))?;
    let n_faces: usize = counts[1].parse().map_err(|e| format!("Bad OFF face count: {e}"))?;
    let mut verts = Vec::with_capacity(n_verts);
    for _ in 0..n_verts {
        let p: Vec<&str> = lines[cursor].split_whitespace().collect();
        cursor += 1;
        verts.push([
            p[0].parse().unwrap_or(0.0),
            p[1].parse().unwrap_or(0.0),
            p[2].parse().unwrap_or(0.0),
        ]);
    }
    let mut faces = Vec::with_capacity(n_faces);
    for _ in 0..n_faces {
        if cursor >= lines.len() {
            break;
        }
        let p: Vec<&str> = lines[cursor].split_whitespace().collect();
        cursor += 1;
        let k: usize = p[0].parse().unwrap_or(0);
        if k >= 3 && p.len() > k {
            let f: Vec<usize> = p[1..=k].iter().filter_map(|s| s.parse().ok()).collect();
            faces.push(f);
        }
    }
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("off_mesh");
    Ok(Mesh::from_part(MeshPart::new(name, verts, faces)))
}

pub fn load_ply(path: &Path) -> Result<Mesh, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read PLY '{}': {e}", path.display()))?;
    let mut lines = text.lines();
    let mut n_verts = 0usize;
    let mut n_faces = 0usize;
    for raw in lines.by_ref() {
        let line = raw.trim();
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.first() == Some(&"element") && p.len() >= 3 {
            if p[1] == "vertex" {
                n_verts = p[2].parse().unwrap_or(0);
            } else if p[1] == "face" {
                n_faces = p[2].parse().unwrap_or(0);
            }
        } else if line == "end_header" {
            break;
        }
    }
    let mut verts = Vec::with_capacity(n_verts);
    for _ in 0..n_verts {
        let Some(raw) = lines.next() else { break };
        let p: Vec<&str> = raw.split_whitespace().collect();
        if p.len() >= 3 {
            verts.push([
                p[0].parse().unwrap_or(0.0),
                p[1].parse().unwrap_or(0.0),
                p[2].parse().unwrap_or(0.0),
            ]);
        }
    }
    let mut faces = Vec::with_capacity(n_faces);
    for _ in 0..n_faces {
        let Some(raw) = lines.next() else { break };
        let p: Vec<&str> = raw.split_whitespace().collect();
        if let Some(k_s) = p.first() {
            let k: usize = k_s.parse().unwrap_or(0);
            if k >= 3 && p.len() > k {
                faces.push(p[1..=k].iter().filter_map(|s| s.parse().ok()).collect());
            }
        }
    }
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("ply_mesh");
    Ok(Mesh::from_part(MeshPart::new(name, verts, faces)))
}

// ---------------------------------------------------------------------------
// glTF 2.0 (.glb / .gltf) mesh importer
// ---------------------------------------------------------------------------

pub fn load_glb(path: &Path) -> Result<Mesh, String> {
    let data = std::fs::read(path)
        .map_err(|e| format!("Failed to read GLB '{}': {e}", path.display()))?;
    if data.len() < 20 || &data[0..4] != b"glTF" {
        return Err(format!("Invalid GLB header in '{}'", path.display()));
    }
    let mut offset = 12usize;
    let mut json_bytes: Option<&[u8]> = None;
    let mut bin_bytes: Vec<u8> = Vec::new();
    while offset + 8 <= data.len() {
        let len = u32::from_le_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]]) as usize;
        let ctype = &data[offset + 4..offset + 8];
        offset += 8;
        if offset + len > data.len() {
            break;
        }
        if ctype == b"JSON" {
            json_bytes = Some(&data[offset..offset + len]);
        } else if ctype == b"BIN\0" {
            bin_bytes = data[offset..offset + len].to_vec();
        }
        offset += len;
    }
    let jb = json_bytes.ok_or("GLB missing JSON chunk")?;
    let gltf: Value = serde_json::from_slice(jb)
        .map_err(|e| format!("Invalid GLB JSON chunk: {e}"))?;
    parse_gltf_meshes(&gltf, &bin_bytes)
}

pub fn load_gltf(path: &Path) -> Result<Mesh, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read glTF '{}': {e}", path.display()))?;
    let gltf: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Invalid glTF JSON: {e}"))?;
    let mut bin = Vec::new();
    if let Some(uri) = gltf["buffers"][0]["uri"].as_str() {
        if let Some((_, b64)) = uri.split_once(";base64,") {
            bin = base64_decode(b64)?;
        } else if let Some(parent) = path.parent() {
            bin = std::fs::read(parent.join(uri)).unwrap_or_default();
        }
    }
    parse_gltf_meshes(&gltf, &bin)
}

fn parse_gltf_meshes(gltf: &Value, bin: &[u8]) -> Result<Mesh, String> {
    let views = gltf["bufferViews"].as_array().ok_or("glTF missing bufferViews")?;
    let accs = gltf["accessors"].as_array().ok_or("glTF missing accessors")?;
    let meshes = gltf["meshes"].as_array().ok_or("glTF missing meshes")?;
    let materials = gltf["materials"].as_array();

    let mut parts = Vec::new();
    for (mi, m) in meshes.iter().enumerate() {
        let base_name = m["name"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| format!("mesh_{}", mi + 1));
        let Some(prims) = m["primitives"].as_array() else {
            continue;
        };
        for prim in prims {
            let Some(pos_idx) = prim["attributes"]["POSITION"].as_u64() else {
                continue;
            };
            let pos_acc = &accs[pos_idx as usize];
            let pos_bv = &views[pos_acc["bufferView"].as_u64().unwrap_or(0) as usize];
            let pos_count = pos_acc["count"].as_u64().unwrap_or(0) as usize;
            let pos_off = pos_bv["byteOffset"].as_u64().unwrap_or(0) as usize
                + pos_acc["byteOffset"].as_u64().unwrap_or(0) as usize;
            let pos_stride = pos_bv["byteStride"].as_u64().unwrap_or(12) as usize;
            let mut verts = Vec::with_capacity(pos_count);
            for i in 0..pos_count {
                let b = pos_off + i * pos_stride;
                if b + 12 > bin.len() {
                    break;
                }
                verts.push([read_f32_le(bin, b), read_f32_le(bin, b + 4), read_f32_le(bin, b + 8)]);
            }

            let mut faces = Vec::new();
            if let Some(idx_i) = prim["indices"].as_u64() {
                let acc = &accs[idx_i as usize];
                let bv = &views[acc["bufferView"].as_u64().unwrap_or(0) as usize];
                let count = acc["count"].as_u64().unwrap_or(0) as usize;
                let comp = acc["componentType"].as_u64().unwrap_or(5125);
                let off = bv["byteOffset"].as_u64().unwrap_or(0) as usize
                    + acc["byteOffset"].as_u64().unwrap_or(0) as usize;
                let mut indices = Vec::with_capacity(count);
                for i in 0..count {
                    let v = match comp {
                        5121 => bin.get(off + i).copied().unwrap_or(0) as usize,
                        5123 => {
                            let b = off + i * 2;
                            if b + 2 <= bin.len() {
                                u16::from_le_bytes([bin[b], bin[b + 1]]) as usize
                            } else {
                                0
                            }
                        }
                        _ => {
                            let b = off + i * 4;
                            if b + 4 <= bin.len() {
                                u32::from_le_bytes([bin[b], bin[b + 1], bin[b + 2], bin[b + 3]]) as usize
                            } else {
                                0
                            }
                        }
                    };
                    indices.push(v);
                }
                for tri in indices.as_chunks::<3>().0 {
                    faces.push(vec![tri[0], tri[1], tri[2]]);
                }
            } else {
                for i in (0..verts.len()).step_by(3) {
                    if i + 2 < verts.len() {
                        faces.push(vec![i, i + 1, i + 2]);
                    }
                }
            }

            let mut color = None;
            if let (Some(mat_i), Some(mats)) = (prim["material"].as_u64(), materials) {
                if let Some(arr) = mats[mat_i as usize]["pbrMetallicRoughness"]["baseColorFactor"].as_array() {
                    if arr.len() >= 3 {
                        color = Some([
                            linear_to_srgb(arr[0].as_f64().unwrap_or(0.8) as f32),
                            linear_to_srgb(arr[1].as_f64().unwrap_or(0.8) as f32),
                            linear_to_srgb(arr[2].as_f64().unwrap_or(0.8) as f32),
                        ]);
                    }
                }
            }

            let mut part = MeshPart::new(base_name.clone(), verts, faces);
            part.color = color;
            parts.push(part);
        }
    }
    Ok(Mesh { parts })
}

fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let val = |c: u8| -> Result<u8, String> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("Invalid base64 byte: {c}")),
        }
    };
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        if chunk.len() < 4 {
            break;
        }
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}
