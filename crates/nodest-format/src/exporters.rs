//! Native 3D exporters for `.nodest`, `.obj` (+ `.mtl`), `.stl` (binary), `.ply` (ASCII),
//! `.off`, and glTF 2.0 (`.glb` / `.gltf`) with rigged skins and keyframe animations.

use crate::animation::{AnimationClip, TrackProperty};
use crate::math::{quat_from_euler_deg, srgb_to_linear, Vec3};
use crate::mesh::{compute_box_uvs, compute_vertex_normals, triangulate_face, Mesh, MeshPart};
use crate::rig::Rig;
use crate::NodestDocument;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fmt::Write as FmtWrite;
use std::path::Path;

fn sanitize_ident(name: &str, fallback: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else if trimmed.chars().next().unwrap().is_ascii_digit() {
        format!("_{trimmed}")
    } else {
        trimmed
    }
}

fn format_f32(v: f32) -> String {
    let r = if v.abs() < 1e-6 { 0.0 } else { (v * 1e6).round() / 1e6 };
    format!("{r}")
}

pub fn export_document(doc: &NodestDocument, target: &Path) -> Result<String, String> {
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create output dir '{}': {e}", parent.display()))?;
        }
    }
    let ext = target
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let mesh = Mesh {
        parts: doc.meshes.clone(),
    };

    match ext.as_str() {
        "nodest" | "json" => {
            doc.save_nodest(target)?;
            Ok("NODEST".to_string())
        }
        "obj" => {
            export_obj(&mesh, target)?;
            Ok("OBJ".to_string())
        }
        "stl" => {
            export_stl_binary(&mesh, target)?;
            Ok("STL".to_string())
        }
        "ply" => {
            export_ply_ascii(&mesh, target)?;
            Ok("PLY".to_string())
        }
        "off" => {
            export_off_ascii(&mesh, target)?;
            Ok("OFF".to_string())
        }
        "glb" => {
            let bytes = build_gltf_glb(doc)?;
            std::fs::write(target, bytes)
                .map_err(|e| format!("Failed to write GLB '{}': {e}", target.display()))?;
            Ok("GLB".to_string())
        }
        "gltf" => {
            let text = build_gltf_embedded(doc)?;
            std::fs::write(target, text)
                .map_err(|e| format!("Failed to write glTF '{}': {e}", target.display()))?;
            Ok("GLTF".to_string())
        }
        _ => Err(format!(
            "Unsupported export extension '.{ext}'. Supported: .nodest, .glb, .gltf, .obj, .stl, .ply, .off"
        )),
    }
}

pub fn export_obj(mesh: &Mesh, target: &Path) -> Result<(), String> {
    let has_colors = mesh.parts.iter().any(|p| p.color.is_some());
    let mut obj = String::from("# Exported by Node Rust\n");
    let mut mtl = String::from("# Materials exported by Node Rust\n");
    let mut seen_mats: HashMap<(u8, u8, u8), String> = HashMap::new();

    if has_colors {
        let mtl_name = format!(
            "{}.mtl",
            target
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("material")
        );
        let _ = writeln!(obj, "mtllib {mtl_name}");
    }

    let mut v_offset = 1usize;
    let mut vt_offset = 1usize;
    for (pi, part) in mesh.parts.iter().enumerate() {
        let pname = sanitize_ident(&part.name, &format!("object_{}", pi + 1));
        let _ = writeln!(obj, "o {pname}");
        if let Some(rgb) = part.color {
            let key = (
                (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            );
            let mat_name = seen_mats.entry(key).or_insert_with(|| {
                let n = format!("mat_{:02x}{:02x}{:02x}", key.0, key.1, key.2);
                let _ = writeln!(mtl, "newmtl {n}");
                let _ = writeln!(
                    mtl,
                    "Kd {} {} {}",
                    format_f32(rgb[0]),
                    format_f32(rgb[1]),
                    format_f32(rgb[2])
                );
                let _ = writeln!(mtl, "d 1.0\n");
                n
            });
            let _ = writeln!(obj, "usemtl {mat_name}");
        }
        for v in &part.vertices {
            let _ = writeln!(
                obj,
                "v {} {} {}",
                format_f32(v[0]),
                format_f32(v[1]),
                format_f32(v[2])
            );
        }
        let uvs = if part.uvs.len() == part.vertices.len() {
            part.uvs.clone()
        } else {
            compute_box_uvs(part)
        };
        for uv in &uvs {
            let _ = writeln!(obj, "vt {} {}", format_f32(uv[0]), format_f32(uv[1]));
        }
        for face in &part.faces {
            obj.push('f');
            for &idx in face {
                let _ = write!(obj, " {}/{}", idx + v_offset, idx + vt_offset);
            }
            obj.push('\n');
        }
        v_offset += part.vertices.len();
        vt_offset += uvs.len();
    }

    std::fs::write(target, obj)
        .map_err(|e| format!("Failed to write OBJ '{}': {e}", target.display()))?;
    if has_colors {
        let mtl_path = target.with_extension("mtl");
        std::fs::write(&mtl_path, mtl)
            .map_err(|e| format!("Failed to write MTL '{}': {e}", mtl_path.display()))?;
    }
    Ok(())
}

pub fn export_stl_binary(mesh: &Mesh, target: &Path) -> Result<(), String> {
    let mut tris: Vec<[Vec3; 3]> = Vec::new();
    for part in &mesh.parts {
        for face in &part.faces {
            for t in triangulate_face(face) {
                tris.push([part.vertices[t[0]], part.vertices[t[1]], part.vertices[t[2]]]);
            }
        }
    }
    let mut out = Vec::with_capacity(84 + tris.len() * 50);
    let mut header = [0u8; 80];
    let label = b"Node Rust Binary STL";
    header[..label.len()].copy_from_slice(label);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());

    for [v0, v1, v2] in tris {
        let n = crate::mesh::triangle_normal(v0, v1, v2);
        for vec in [n, v0, v1, v2] {
            for c in vec {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }

    std::fs::write(target, out)
        .map_err(|e| format!("Failed to write STL '{}': {e}", target.display()))
}

pub fn export_ply_ascii(mesh: &Mesh, target: &Path) -> Result<(), String> {
    let mut verts: Vec<(Vec3, Option<Vec3>)> = Vec::new();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    let has_colors = mesh.parts.iter().any(|p| p.color.is_some());
    let mut offset = 0usize;
    for part in &mesh.parts {
        for &v in &part.vertices {
            verts.push((v, part.color));
        }
        for f in &part.faces {
            faces.push(f.iter().map(|i| i + offset).collect());
        }
        offset += part.vertices.len();
    }
    let mut s = String::from("ply\nformat ascii 1.0\n");
    let _ = writeln!(s, "element vertex {}", verts.len());
    s.push_str("property float x\nproperty float y\nproperty float z\n");
    if has_colors {
        s.push_str("property uchar red\nproperty uchar green\nproperty uchar blue\n");
    }
    let _ = writeln!(s, "element face {}", faces.len());
    s.push_str("property list uchar int vertex_indices\nend_header\n");
    for (v, col) in &verts {
        let _ = write!(
            s,
            "{} {} {}",
            format_f32(v[0]),
            format_f32(v[1]),
            format_f32(v[2])
        );
        if has_colors {
            let c = col.unwrap_or([0.8, 0.8, 0.8]);
            let _ = write!(
                s,
                " {} {} {}",
                (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (c[2].clamp(0.0, 1.0) * 255.0).round() as u8
            );
        }
        s.push('\n');
    }
    for f in &faces {
        let _ = write!(s, "{}", f.len());
        for idx in f {
            let _ = write!(s, " {idx}");
        }
        s.push('\n');
    }
    std::fs::write(target, s)
        .map_err(|e| format!("Failed to write PLY '{}': {e}", target.display()))
}

pub fn export_off_ascii(mesh: &Mesh, target: &Path) -> Result<(), String> {
    let mut verts: Vec<Vec3> = Vec::new();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    let mut offset = 0usize;
    for part in &mesh.parts {
        verts.extend_from_slice(&part.vertices);
        for f in &part.faces {
            faces.push(f.iter().map(|i| i + offset).collect());
        }
        offset += part.vertices.len();
    }
    let mut s = format!("OFF\n{} {} 0\n", verts.len(), faces.len());
    for v in &verts {
        let _ = writeln!(
            s,
            "{} {} {}",
            format_f32(v[0]),
            format_f32(v[1]),
            format_f32(v[2])
        );
    }
    for f in &faces {
        let _ = write!(s, "{}", f.len());
        for idx in f {
            let _ = write!(s, " {idx}");
        }
        s.push('\n');
    }
    std::fs::write(target, s)
        .map_err(|e| format!("Failed to write OFF '{}': {e}", target.display()))
}

// ---------------------------------------------------------------------------
// glTF 2.0 (.glb / .gltf) with PBR colors, rigged skins, and animations
// ---------------------------------------------------------------------------

struct BinBuilder {
    data: Vec<u8>,
    buffer_views: Vec<Value>,
    accessors: Vec<Value>,
}

impl BinBuilder {
    fn new() -> Self {
        Self {
            data: Vec::new(),
            buffer_views: Vec::new(),
            accessors: Vec::new(),
        }
    }

    fn align4(&mut self) {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
    }

    fn push_view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.align4();
        let offset = self.data.len();
        self.data.extend_from_slice(bytes);
        let idx = self.buffer_views.len();
        let mut view = json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bytes.len(),
        });
        if let Some(t) = target {
            view["target"] = json!(t);
        }
        self.buffer_views.push(view);
        idx
    }

    fn push_vec3_f32(&mut self, vals: &[Vec3], with_minmax: bool, target: Option<u32>) -> usize {
        let mut bytes = Vec::with_capacity(vals.len() * 12);
        let mut mn = [f32::INFINITY; 3];
        let mut mx = [f32::NEG_INFINITY; 3];
        for v in vals {
            for i in 0..3 {
                bytes.extend_from_slice(&v[i].to_le_bytes());
                if v[i] < mn[i] {
                    mn[i] = v[i];
                }
                if v[i] > mx[i] {
                    mx[i] = v[i];
                }
            }
        }
        let bv = self.push_view(&bytes, target);
        let idx = self.accessors.len();
        let mut acc = json!({
            "bufferView": bv,
            "componentType": 5126, // FLOAT
            "count": vals.len(),
            "type": "VEC3",
        });
        if with_minmax && !vals.is_empty() {
            acc["min"] = json!(mn);
            acc["max"] = json!(mx);
        }
        self.accessors.push(acc);
        idx
    }

    fn push_vec2_f32(&mut self, vals: &[[f32; 2]], target: Option<u32>) -> usize {
        let mut bytes = Vec::with_capacity(vals.len() * 8);
        for v in vals {
            bytes.extend_from_slice(&v[0].to_le_bytes());
            bytes.extend_from_slice(&v[1].to_le_bytes());
        }
        let bv = self.push_view(&bytes, target);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "VEC2",
        }));
        idx
    }

    fn push_vec4_f32(&mut self, vals: &[[f32; 4]], target: Option<u32>) -> usize {
        let mut bytes = Vec::with_capacity(vals.len() * 16);
        for v in vals {
            for c in v {
                bytes.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_view(&bytes, target);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "VEC4",
        }));
        idx
    }

    fn push_vec4_u16(&mut self, vals: &[[u16; 4]], target: Option<u32>) -> usize {
        let mut bytes = Vec::with_capacity(vals.len() * 8);
        for v in vals {
            for c in v {
                bytes.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_view(&bytes, target);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5123, // UNSIGNED_SHORT
            "count": vals.len(),
            "type": "VEC4",
        }));
        idx
    }

    fn push_indices_u32(&mut self, indices: &[u32]) -> usize {
        let mut bytes = Vec::with_capacity(indices.len() * 4);
        for &i in indices {
            bytes.extend_from_slice(&i.to_le_bytes());
        }
        let bv = self.push_view(&bytes, Some(34963)); // ELEMENT_ARRAY_BUFFER
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5125, // UNSIGNED_INT
            "count": indices.len(),
            "type": "SCALAR",
        }));
        idx
    }

    fn push_scalars_f32(&mut self, vals: &[f32], with_minmax: bool) -> usize {
        let mut bytes = Vec::with_capacity(vals.len() * 4);
        let mut mn = f32::INFINITY;
        let mut mx = f32::NEG_INFINITY;
        for &v in vals {
            bytes.extend_from_slice(&v.to_le_bytes());
            if v < mn {
                mn = v;
            }
            if v > mx {
                mx = v;
            }
        }
        let bv = self.push_view(&bytes, None);
        let idx = self.accessors.len();
        let mut acc = json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "SCALAR",
        });
        if with_minmax && !vals.is_empty() {
            acc["min"] = json!([mn]);
            acc["max"] = json!([mx]);
        }
        self.accessors.push(acc);
        idx
    }

    fn push_mat4_f32(&mut self, mats: &[[f32; 16]]) -> usize {
        let mut bytes = Vec::with_capacity(mats.len() * 64);
        for m in mats {
            for &c in m {
                bytes.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_view(&bytes, None);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": mats.len(),
            "type": "MAT4",
        }));
        idx
    }
}

fn build_gltf_payload(doc: &NodestDocument) -> (Value, Vec<u8>) {
    let mut bin = BinBuilder::new();
    let mut nodes: Vec<Value> = Vec::new();
    let mut meshes: Vec<Value> = Vec::new();
    let mut materials: Vec<Value> = Vec::new();
    let mut skins: Vec<Value> = Vec::new();
    let mut scene_roots: Vec<usize> = Vec::new();
    let mut bone_node_map: HashMap<String, usize> = HashMap::new();
    let mut primary_skin: Option<usize> = None;

    // 1. Export rigs as glTF node hierarchies + skin inverseBindMatrices
    if let Some(rig) = doc.rigs.first() {
        primary_skin = export_rig_to_gltf(rig, &mut bin, &mut nodes, &mut skins, &mut scene_roots, &mut bone_node_map);
    }

    // 2. Export mesh parts
    for part in &doc.meshes {
        let Some(node_idx) = export_part_to_gltf(
            part,
            primary_skin,
            &mut bin,
            &mut meshes,
            &mut materials,
            &mut nodes,
        ) else {
            continue;
        };
        scene_roots.push(node_idx);
    }

    // 3. Export animation clips
    let mut animations: Vec<Value> = Vec::new();
    for clip in &doc.animations {
        if let Some(anim_val) = export_clip_to_gltf(clip, &bone_node_map, &mut bin) {
            animations.push(anim_val);
        }
    }

    bin.align4();
    let mut gltf = json!({
        "asset": {
            "version": "2.0",
            "generator": "Node Rust nodest-format v0.1.0",
        },
        "scene": 0,
        "scenes": [{ "nodes": scene_roots }],
        "nodes": nodes,
        "meshes": meshes,
        "bufferViews": bin.buffer_views,
        "accessors": bin.accessors,
        "buffers": [{ "byteLength": bin.data.len() }],
    });
    if !materials.is_empty() {
        gltf["materials"] = json!(materials);
    }
    if !skins.is_empty() {
        gltf["skins"] = json!(skins);
    }
    if !animations.is_empty() {
        gltf["animations"] = json!(animations);
    }
    (gltf, bin.data)
}

fn export_rig_to_gltf(
    rig: &Rig,
    bin: &mut BinBuilder,
    nodes: &mut Vec<Value>,
    skins: &mut Vec<Value>,
    scene_roots: &mut Vec<usize>,
    bone_node_map: &mut HashMap<String, usize>,
) -> Option<usize> {
    if rig.bones.is_empty() {
        return None;
    }
    let base_idx = nodes.len();
    let mut joint_indices = Vec::with_capacity(rig.bones.len());
    let mut children_map: Vec<Vec<usize>> = vec![Vec::new(); rig.bones.len()];

    for (bi, bone) in rig.bones.iter().enumerate() {
        let node_idx = base_idx + bi;
        joint_indices.push(node_idx);
        bone_node_map.insert(bone.name.clone(), node_idx);
        if let Some(parent_bi) = bone.parent {
            if parent_bi < rig.bones.len() {
                children_map[parent_bi].push(node_idx);
            }
        }
    }
    for (bi, bone) in rig.bones.iter().enumerate() {
        let rot_q = quat_from_euler_deg(bone.rest_rotation);
        let mut node = json!({
            "name": bone.name,
            "translation": bone.rest_position,
            "rotation": rot_q,
            "scale": bone.rest_scale,
        });
        if !children_map[bi].is_empty() {
            node["children"] = json!(children_map[bi]);
        }
        nodes.push(node);
        if bone.parent.is_none() {
            scene_roots.push(base_idx + bi);
        }
    }

    let ibm_mats: Vec<[f32; 16]> = rig.inverse_bind_matrices().into_iter().map(|m| m.m).collect();
    let ibm_acc = bin.push_mat4_f32(&ibm_mats);
    let skin_idx = skins.len();
    skins.push(json!({
        "name": rig.name,
        "joints": joint_indices,
        "skeleton": joint_indices[0],
        "inverseBindMatrices": ibm_acc,
    }));
    Some(skin_idx)
}

fn export_part_to_gltf(
    part: &MeshPart,
    primary_skin: Option<usize>,
    bin: &mut BinBuilder,
    meshes: &mut Vec<Value>,
    materials: &mut Vec<Value>,
    nodes: &mut Vec<Value>,
) -> Option<usize> {
    if part.vertices.is_empty() || part.faces.is_empty() {
        return None;
    }
    let mut indices: Vec<u32> = Vec::new();
    for f in &part.faces {
        for tri in triangulate_face(f) {
            indices.push(tri[0] as u32);
            indices.push(tri[1] as u32);
            indices.push(tri[2] as u32);
        }
    }
    if indices.is_empty() {
        return None;
    }
    let normals = if part.normals.len() == part.vertices.len() {
        part.normals.clone()
    } else {
        compute_vertex_normals(part)
    };
    let uvs = if part.uvs.len() == part.vertices.len() {
        part.uvs.clone()
    } else {
        compute_box_uvs(part)
    };

    let pos_acc = bin.push_vec3_f32(&part.vertices, true, Some(34962));
    let nrm_acc = bin.push_vec3_f32(&normals, false, Some(34962));
    let uv_acc = bin.push_vec2_f32(&uvs, Some(34962));
    let idx_acc = bin.push_indices_u32(&indices);

    let mut attrs = json!({
        "POSITION": pos_acc,
        "NORMAL": nrm_acc,
        "TEXCOORD_0": uv_acc,
    });
    let attach_skin = primary_skin.is_some() && part.skin.len() == part.vertices.len();
    if attach_skin {
        let joints: Vec<[u16; 4]> = part.skin.iter().map(|s| s.joints).collect();
        let weights: Vec<[f32; 4]> = part.skin.iter().map(|s| s.weights).collect();
        attrs["JOINTS_0"] = json!(bin.push_vec4_u16(&joints, Some(34962)));
        attrs["WEIGHTS_0"] = json!(bin.push_vec4_f32(&weights, Some(34962)));
    }

    let mut prim = json!({
        "attributes": attrs,
        "indices": idx_acc,
    });
    if let Some(rgb) = part.color {
        let mat_idx = materials.len();
        materials.push(json!({
            "name": format!("mat_{}", sanitize_ident(&part.name, "part")),
            "pbrMetallicRoughness": {
                "baseColorFactor": [
                    srgb_to_linear(rgb[0]),
                    srgb_to_linear(rgb[1]),
                    srgb_to_linear(rgb[2]),
                    1.0
                ],
                "metallicFactor": 0.0,
                "roughnessFactor": 0.8,
            }
        }));
        prim["material"] = json!(mat_idx);
    }

    let mesh_idx = meshes.len();
    meshes.push(json!({
        "name": part.name,
        "primitives": [prim],
    }));

    let mut node = json!({
        "name": part.name,
        "mesh": mesh_idx,
    });
    if attach_skin {
        node["skin"] = json!(primary_skin.unwrap());
    }
    let node_idx = nodes.len();
    nodes.push(node);
    Some(node_idx)
}

fn export_clip_to_gltf(
    clip: &AnimationClip,
    bone_node_map: &HashMap<String, usize>,
    bin: &mut BinBuilder,
) -> Option<Value> {
    let mut samplers: Vec<Value> = Vec::new();
    let mut channels: Vec<Value> = Vec::new();
    for track in &clip.tracks {
        let Some(&node_idx) = bone_node_map.get(&track.target) else {
            continue;
        };
        if track.keyframes.is_empty() {
            continue;
        }
        let times: Vec<f32> = track.keyframes.iter().map(|k| k.time).collect();
        let input_acc = bin.push_scalars_f32(&times, true);
        let (path, output_acc) = match track.property {
            TrackProperty::Position => {
                let vals: Vec<Vec3> = track.keyframes.iter().map(|k| k.value).collect();
                ("translation", bin.push_vec3_f32(&vals, false, None))
            }
            TrackProperty::Rotation => {
                let vals: Vec<[f32; 4]> = track
                    .keyframes
                    .iter()
                    .map(|k| quat_from_euler_deg(k.value))
                    .collect();
                ("rotation", bin.push_vec4_f32(&vals, None))
            }
            TrackProperty::Scale => {
                let vals: Vec<Vec3> = track.keyframes.iter().map(|k| k.value).collect();
                ("scale", bin.push_vec3_f32(&vals, false, None))
            }
            TrackProperty::CameraFov => continue,
        };
        let sampler_idx = samplers.len();
        samplers.push(json!({
            "input": input_acc,
            "output": output_acc,
            "interpolation": "LINEAR",
        }));
        channels.push(json!({
            "sampler": sampler_idx,
            "target": {
                "node": node_idx,
                "path": path,
            },
        }));
    }
    if channels.is_empty() {
        None
    } else {
        Some(json!({
            "name": clip.name,
            "samplers": samplers,
            "channels": channels,
        }))
    }
}

pub fn build_gltf_glb(doc: &NodestDocument) -> Result<Vec<u8>, String> {
    let (gltf, bin_data) = build_gltf_payload(doc);
    let mut json_bytes = serde_json::to_vec(&gltf)
        .map_err(|e| format!("Failed to serialize glTF JSON: {e}"))?;
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }
    let total_len = 12 + 8 + json_bytes.len() + 8 + bin_data.len();
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&0x4654_6C67u32.to_le_bytes()); // "glTF"
    out.extend_from_slice(&2u32.to_le_bytes()); // version 2
    out.extend_from_slice(&(total_len as u32).to_le_bytes());

    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes()); // "JSON"
    out.extend_from_slice(&json_bytes);

    out.extend_from_slice(&(bin_data.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes()); // "BIN\0"
    out.extend_from_slice(&bin_data);
    Ok(out)
}

pub fn build_gltf_embedded(doc: &NodestDocument) -> Result<String, String> {
    let (mut gltf, bin_data) = build_gltf_payload(doc);
    let b64 = base64_encode(&bin_data);
    gltf["buffers"] = json!([{
        "byteLength": bin_data.len(),
        "uri": format!("data:application/octet-stream;base64,{b64}"),
    }]);
    serde_json::to_string_pretty(&gltf)
        .map(|s| format!("{s}\n"))
        .map_err(|e| format!("Failed to serialize glTF JSON: {e}"))
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}
