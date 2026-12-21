//! Immutable-style right-handed Y-up CCW 3D mesh representation, primitives, and transforms.

use crate::math::{cross, deg_to_rad, normalize, sub, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

fn default_material_scale() -> [f32; 2] {
    [1.0, 1.0]
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct SkinBinding {
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}

impl Default for SkinBinding {
    fn default() -> Self {
        Self {
            joints: [0; 4],
            weights: [0.0; 4],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeshPart {
    pub name: String,
    pub vertices: Vec<Vec3>,
    pub faces: Vec<Vec<usize>>,
    #[serde(default)]
    pub normals: Vec<Vec3>,
    #[serde(default)]
    pub uvs: Vec<[f32; 2]>,
    #[serde(default)]
    pub color: Option<Vec3>,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default = "default_material_scale")]
    pub material_scale: [f32; 2],
    #[serde(default)]
    pub skin: Vec<SkinBinding>,
}

impl MeshPart {
    pub fn new(name: impl Into<String>, vertices: Vec<Vec3>, faces: Vec<Vec<usize>>) -> Self {
        let mut part = Self {
            name: name.into(),
            vertices,
            faces,
            normals: Vec::new(),
            uvs: Vec::new(),
            color: None,
            material: None,
            material_scale: [1.0, 1.0],
            skin: Vec::new(),
        };
        part.recompute_normals();
        part.uvs = compute_box_uvs(&part);
        part
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        if self.vertices.is_empty() {
            return ([0.0; 3], [0.0; 3]);
        }
        let mut mn = self.vertices[0];
        let mut mx = self.vertices[0];
        for v in &self.vertices[1..] {
            for i in 0..3 {
                if v[i] < mn[i] {
                    mn[i] = v[i];
                }
                if v[i] > mx[i] {
                    mx[i] = v[i];
                }
            }
        }
        (mn, mx)
    }

    pub fn recompute_normals(&mut self) {
        self.normals = compute_vertex_normals(self);
    }

    pub fn ensure_uvs(&mut self) {
        if self.uvs.len() != self.vertices.len() {
            self.uvs = compute_box_uvs(self);
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Mesh {
    pub parts: Vec<MeshPart>,
}

impl Mesh {
    pub fn from_part(part: MeshPart) -> Self {
        Self { parts: vec![part] }
    }

    pub fn part_count(&self) -> usize {
        self.parts.len()
    }

    pub fn vertex_count(&self) -> usize {
        self.parts.iter().map(|p| p.vertices.len()).sum()
    }

    pub fn face_count(&self) -> usize {
        self.parts.iter().map(|p| p.faces.len()).sum()
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut initialized = false;
        let mut mn = [0.0f32; 3];
        let mut mx = [0.0f32; 3];
        for part in &self.parts {
            for v in &part.vertices {
                if !initialized {
                    mn = *v;
                    mx = *v;
                    initialized = true;
                } else {
                    for i in 0..3 {
                        if v[i] < mn[i] {
                            mn[i] = v[i];
                        }
                        if v[i] > mx[i] {
                            mx[i] = v[i];
                        }
                    }
                }
            }
        }
        (mn, mx)
    }

    pub fn size(&self) -> Vec3 {
        let (mn, mx) = self.bounds();
        [mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]]
    }
}

pub fn triangulate_face(face: &[usize]) -> Vec<[usize; 3]> {
    if face.len() < 3 {
        return Vec::new();
    }
    let v0 = face[0];
    (1..face.len() - 1)
        .map(|i| [v0, face[i], face[i + 1]])
        .collect()
}

pub fn triangle_normal(v0: Vec3, v1: Vec3, v2: Vec3) -> Vec3 {
    normalize(cross(sub(v1, v0), sub(v2, v0)))
}

pub fn compute_vertex_normals(part: &MeshPart) -> Vec<Vec3> {
    let mut acc = vec![[0.0f32; 3]; part.vertices.len()];
    for face in &part.faces {
        for tri in triangulate_face(face) {
            let (Some(&a), Some(&b), Some(&c)) = (
                part.vertices.get(tri[0]),
                part.vertices.get(tri[1]),
                part.vertices.get(tri[2]),
            ) else {
                continue;
            };
            let n = cross(sub(b, a), sub(c, a));
            for idx in tri {
                acc[idx][0] += n[0];
                acc[idx][1] += n[1];
                acc[idx][2] += n[2];
            }
        }
    }
    acc.into_iter().map(normalize).collect()
}

pub fn compute_box_uvs(part: &MeshPart) -> Vec<[f32; 2]> {
    let (mn, mx) = part.bounds();
    let dx = (mx[0] - mn[0]).max(1e-5);
    let dy = (mx[1] - mn[1]).max(1e-5);
    let dz = (mx[2] - mn[2]).max(1e-5);
    let sx = part.material_scale[0];
    let sy = part.material_scale[1];

    part.vertices
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let n = part.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
            let ax = n[0].abs();
            let ay = n[1].abs();
            let az = n[2].abs();
            let (u, w) = if ay >= ax && ay >= az {
                ((v[0] - mn[0]) / dx, (v[2] - mn[2]) / dz)
            } else if ax >= az {
                ((v[2] - mn[2]) / dz, (v[1] - mn[1]) / dy)
            } else {
                ((v[0] - mn[0]) / dx, (v[1] - mn[1]) / dy)
            };
            [u * sx, w * sy]
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Primitives (right-handed Y-up, strict outward CCW winding)
// ---------------------------------------------------------------------------

pub fn make_cube(width: f32, height: f32, depth: f32) -> Mesh {
    let hx = width.max(1e-4) * 0.5;
    let hy = height.max(1e-4) * 0.5;
    let hz = depth.max(1e-4) * 0.5;
    let vertices = vec![
        [-hx, -hy, -hz],
        [hx, -hy, -hz],
        [hx, hy, -hz],
        [-hx, hy, -hz],
        [-hx, -hy, hz],
        [hx, -hy, hz],
        [hx, hy, hz],
        [-hx, hy, hz],
    ];
    let faces = vec![
        vec![4, 5, 6, 7], // +Z
        vec![1, 0, 3, 2], // -Z
        vec![5, 1, 2, 6], // +X
        vec![0, 4, 7, 3], // -X
        vec![7, 6, 2, 3], // +Y
        vec![0, 1, 5, 4], // -Y
    ];
    Mesh::from_part(MeshPart::new("cube", vertices, faces))
}

pub fn make_plane(width: f32, depth: f32, subdivisions: usize) -> Mesh {
    let sub = subdivisions.max(1);
    let hw = width.max(1e-4) * 0.5;
    let hd = depth.max(1e-4) * 0.5;
    let mut vertices = Vec::with_capacity((sub + 1) * (sub + 1));
    let mut faces = Vec::with_capacity(sub * sub);
    for z in 0..=sub {
        let tz = z as f32 / sub as f32;
        let pz = -hd + tz * depth;
        for x in 0..=sub {
            let tx = x as f32 / sub as f32;
            let px = -hw + tx * width;
            vertices.push([px, 0.0, pz]);
        }
    }
    let row = sub + 1;
    for z in 0..sub {
        for x in 0..sub {
            let i0 = z * row + x;
            let i1 = i0 + 1;
            let i2 = i0 + row + 1;
            let i3 = i0 + row;
            faces.push(vec![i0, i3, i2, i1]); // +Y normal
        }
    }
    Mesh::from_part(MeshPart::new("plane", vertices, faces))
}

pub fn make_sphere(radius: f32, segments: usize, rings: usize) -> Mesh {
    let r = radius.max(1e-4);
    let seg = segments.max(3);
    let rng = rings.max(2);

    let mut vertices = Vec::new();
    let mut faces = Vec::new();

    vertices.push([0.0, r, 0.0]); // north pole = 0
    for ring in 1..rng {
        let phi = PI * (ring as f32 / rng as f32);
        let y = r * phi.cos();
        let ring_r = r * phi.sin();
        for s in 0..seg {
            let theta = TAU * (s as f32 / seg as f32);
            vertices.push([ring_r * theta.cos(), y, ring_r * theta.sin()]);
        }
    }
    let south = vertices.len();
    vertices.push([0.0, -r, 0.0]);

    for s in 0..seg {
        let next = (s + 1) % seg;
        faces.push(vec![0, 1 + next, 1 + s]);
    }
    for ring in 0..(rng - 2) {
        let r0 = 1 + ring * seg;
        let r1 = r0 + seg;
        for s in 0..seg {
            let next = (s + 1) % seg;
            faces.push(vec![r0 + s, r0 + next, r1 + next, r1 + s]);
        }
    }
    let last_ring = 1 + (rng - 2) * seg;
    for s in 0..seg {
        let next = (s + 1) % seg;
        faces.push(vec![last_ring + s, last_ring + next, south]);
    }

    Mesh::from_part(MeshPart::new("sphere", vertices, faces))
}

pub fn make_cylinder(radius_bottom: f32, radius_top: f32, height: f32, segments: usize) -> Mesh {
    let seg = segments.max(3);
    let hy = height.max(1e-4) * 0.5;
    let rb = radius_bottom.max(0.0);
    let rt = radius_top.max(0.0);

    let mut vertices = Vec::new();
    let mut faces = Vec::new();

    let bot_center = 0usize;
    vertices.push([0.0, -hy, 0.0]);
    let bot_start = vertices.len();
    for s in 0..seg {
        let a = TAU * (s as f32 / seg as f32);
        vertices.push([rb * a.cos(), -hy, rb * a.sin()]);
    }
    let top_center = vertices.len();
    vertices.push([0.0, hy, 0.0]);
    let top_start = vertices.len();
    for s in 0..seg {
        let a = TAU * (s as f32 / seg as f32);
        vertices.push([rt * a.cos(), hy, rt * a.sin()]);
    }

    for s in 0..seg {
        let next = (s + 1) % seg;
        let b0 = bot_start + s;
        let b1 = bot_start + next;
        let t0 = top_start + s;
        let t1 = top_start + next;
        if rt <= 1e-6 {
            faces.push(vec![b1, b0, top_center]);
        } else if rb <= 1e-6 {
            faces.push(vec![bot_center, t0, t1]);
        } else {
            faces.push(vec![b1, b0, t0, t1]);
        }
        if rb > 1e-6 {
            faces.push(vec![bot_center, b0, b1]);
        }
        if rt > 1e-6 {
            faces.push(vec![top_center, t1, t0]);
        }
    }

    let name = if rt <= 1e-6 { "cone" } else { "cylinder" };
    Mesh::from_part(MeshPart::new(name, vertices, faces))
}

pub fn make_cone(radius: f32, height: f32, segments: usize) -> Mesh {
    make_cylinder(radius, 0.0, height, segments)
}

pub fn make_pyramid(base: f32, height: f32, sides: usize) -> Mesh {
    let n = sides.max(3);
    let hy = height.max(1e-4) * 0.5;
    let r = if n == 4 {
        base.max(1e-4) * (2.0_f32.sqrt() * 0.5)
    } else {
        base.max(1e-4) * 0.5
    };
    let angle_offset = if n == 4 { PI * 0.25 } else { 0.0 };

    let mut vertices = Vec::with_capacity(n + 2);
    let mut faces = Vec::with_capacity(n * 2);
    for i in 0..n {
        let a = angle_offset + TAU * (i as f32 / n as f32);
        vertices.push([r * a.cos(), -hy, r * a.sin()]);
    }
    let apex = n;
    vertices.push([0.0, hy, 0.0]);
    let bot_center = n + 1;
    vertices.push([0.0, -hy, 0.0]);

    for i in 0..n {
        let next = (i + 1) % n;
        faces.push(vec![next, i, apex]);
        faces.push(vec![bot_center, i, next]);
    }
    Mesh::from_part(MeshPart::new("pyramid", vertices, faces))
}

pub fn make_capsule(radius: f32, body_height: f32, segments: usize, rings: usize) -> Mesh {
    let r = radius.max(1e-4);
    let seg = segments.max(6);
    let hemi = rings.max(2);
    let half_h = body_height.max(0.0) * 0.5;

    let mut vertices = Vec::new();
    let mut faces = Vec::new();

    vertices.push([0.0, half_h + r, 0.0]); // top pole
    for i in 1..=hemi {
        let phi = (PI * 0.5) * (i as f32 / hemi as f32);
        let y = half_h + r * phi.cos();
        let rr = r * phi.sin();
        for s in 0..seg {
            let theta = TAU * (s as f32 / seg as f32);
            vertices.push([rr * theta.cos(), y, rr * theta.sin()]);
        }
    }
    for i in 0..hemi {
        let phi = (PI * 0.5) + (PI * 0.5) * (i as f32 / hemi as f32);
        let y = -half_h + r * phi.cos();
        let rr = r * phi.sin();
        for s in 0..seg {
            let theta = TAU * (s as f32 / seg as f32);
            vertices.push([rr * theta.cos(), y, rr * theta.sin()]);
        }
    }
    let bot_pole = vertices.len();
    vertices.push([0.0, -half_h - r, 0.0]);

    let ring_count = hemi * 2;
    for s in 0..seg {
        let next = (s + 1) % seg;
        faces.push(vec![0, 1 + next, 1 + s]);
    }
    for ring in 0..(ring_count - 1) {
        let r0 = 1 + ring * seg;
        let r1 = r0 + seg;
        for s in 0..seg {
            let next = (s + 1) % seg;
            faces.push(vec![r0 + s, r0 + next, r1 + next, r1 + s]);
        }
    }
    let last_ring = 1 + (ring_count - 1) * seg;
    for s in 0..seg {
        let next = (s + 1) % seg;
        faces.push(vec![last_ring + s, last_ring + next, bot_pole]);
    }

    Mesh::from_part(MeshPart::new("capsule", vertices, faces))
}

pub fn make_torus(major_r: f32, minor_r: f32, major_seg: usize, minor_seg: usize) -> Mesh {
    let maj = major_r.max(1e-4);
    let min_r = minor_r.max(1e-4);
    let u_seg = major_seg.max(6);
    let v_seg = minor_seg.max(4);

    let mut vertices = Vec::with_capacity(u_seg * v_seg);
    let mut faces = Vec::with_capacity(u_seg * v_seg);
    for u in 0..u_seg {
        let theta = TAU * (u as f32 / u_seg as f32);
        let (ct, st) = (theta.cos(), theta.sin());
        for v in 0..v_seg {
            let phi = TAU * (v as f32 / v_seg as f32);
            let rr = maj + min_r * phi.cos();
            vertices.push([rr * ct, min_r * phi.sin(), rr * st]);
        }
    }
    for u in 0..u_seg {
        let nu = (u + 1) % u_seg;
        for v in 0..v_seg {
            let nv = (v + 1) % v_seg;
            let i0 = u * v_seg + v;
            let i1 = nu * v_seg + v;
            let i2 = nu * v_seg + nv;
            let i3 = u * v_seg + nv;
            faces.push(vec![i0, i3, i2, i1]);
        }
    }
    Mesh::from_part(MeshPart::new("torus", vertices, faces))
}

// ---------------------------------------------------------------------------
// Transforms & styling
// ---------------------------------------------------------------------------

pub fn move_mesh(mesh: &Mesh, x: f32, y: f32, z: f32) -> Mesh {
    let mut out = mesh.clone();
    for part in &mut out.parts {
        for v in &mut part.vertices {
            v[0] += x;
            v[1] += y;
            v[2] += z;
        }
    }
    out
}

pub fn rotate_mesh(mesh: &Mesh, rx_deg: f32, ry_deg: f32, rz_deg: f32) -> Mesh {
    let (sx, cx) = deg_to_rad(rx_deg).sin_cos();
    let (sy, cy) = deg_to_rad(ry_deg).sin_cos();
    let (sz, cz) = deg_to_rad(rz_deg).sin_cos();
    let mut out = mesh.clone();
    for part in &mut out.parts {
        for v in &mut part.vertices {
            // Rx
            let y1 = v[1] * cx - v[2] * sx;
            let z1 = v[1] * sx + v[2] * cx;
            let x1 = v[0];
            // Ry
            let x2 = x1 * cy + z1 * sy;
            let z2 = -x1 * sy + z1 * cy;
            let y2 = y1;
            // Rz
            v[0] = x2 * cz - y2 * sz;
            v[1] = x2 * sz + y2 * cz;
            v[2] = z2;
        }
        part.recompute_normals();
    }
    out
}

pub fn scale_mesh(mesh: &Mesh, sx: f32, sy: f32, sz: f32) -> Mesh {
    let flip = (sx * sy * sz) < 0.0;
    let mut out = mesh.clone();
    for part in &mut out.parts {
        for v in &mut part.vertices {
            v[0] *= sx;
            v[1] *= sy;
            v[2] *= sz;
        }
        if flip {
            for f in &mut part.faces {
                f.reverse();
            }
        }
        part.recompute_normals();
    }
    out
}

pub fn color_mesh(mesh: &Mesh, rgb: Vec3) -> Mesh {
    let mut out = mesh.clone();
    let clamped = [
        rgb[0].clamp(0.0, 1.0),
        rgb[1].clamp(0.0, 1.0),
        rgb[2].clamp(0.0, 1.0),
    ];
    for part in &mut out.parts {
        part.color = Some(clamped);
    }
    out
}

pub fn material_mesh(mesh: &Mesh, path: impl Into<String>, repeat_x: f32, repeat_y: f32) -> Mesh {
    let p = path.into();
    let mut out = mesh.clone();
    for part in &mut out.parts {
        part.material = Some(p.clone());
        part.material_scale = [repeat_x.max(0.001), repeat_y.max(0.001)];
        part.uvs = compute_box_uvs(part);
    }
    out
}

pub fn rename_mesh(mesh: &Mesh, label: &str) -> Mesh {
    let mut out = mesh.clone();
    if out.parts.len() == 1 {
        out.parts[0].name = label.to_string();
    } else {
        for (i, part) in out.parts.iter_mut().enumerate() {
            part.name = format!("{}_{}", label, i + 1);
        }
    }
    out
}

pub fn merge_meshes(meshes: &[Mesh]) -> Mesh {
    let mut parts = Vec::new();
    for m in meshes {
        parts.extend(m.parts.iter().cloned());
    }
    Mesh { parts }
}

pub fn parse_color_str(spec: &str) -> Result<Vec3, String> {
    let s = spec.trim().to_ascii_lowercase();
    let named = match s.as_str() {
        "black" => Some([0.05, 0.05, 0.05]),
        "white" => Some([1.0, 1.0, 1.0]),
        "gray" | "grey" => Some([0.5, 0.5, 0.5]),
        "red" => Some([0.9, 0.15, 0.15]),
        "green" => Some([0.15, 0.78, 0.25]),
        "blue" => Some([0.12, 0.45, 0.92]),
        "yellow" => Some([0.96, 0.82, 0.18]),
        "orange" => Some([0.95, 0.52, 0.12]),
        "purple" => Some([0.58, 0.25, 0.85]),
        "cyan" => Some([0.12, 0.82, 0.86]),
        "brown" => Some([0.48, 0.30, 0.16]),
        "pink" => Some([0.96, 0.48, 0.72]),
        _ => None,
    };
    if let Some(rgb) = named {
        return Ok(rgb);
    }
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 3 {
            let mut vals = [0.0f32; 3];
            for (i, ch) in hex.chars().enumerate() {
                let d = ch
                    .to_digit(16)
                    .ok_or_else(|| format!("Invalid hex color: {}", spec))?;
                vals[i] = ((d * 17) as f32) / 255.0;
            }
            return Ok(vals);
        }
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16)
                .map_err(|_| format!("Invalid hex color: {}", spec))?;
            let g = u8::from_str_radix(&hex[2..4], 16)
                .map_err(|_| format!("Invalid hex color: {}", spec))?;
            let b = u8::from_str_radix(&hex[4..6], 16)
                .map_err(|_| format!("Invalid hex color: {}", spec))?;
            return Ok([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]);
        }
    }
    Err(format!("Invalid color specification: '{}'", spec))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed_volume(mesh: &Mesh) -> f32 {
        let mut vol = 0.0f32;
        for p in &mesh.parts {
            for f in &p.faces {
                for tri in triangulate_face(f) {
                    let v0 = p.vertices[tri[0]];
                    let v1 = p.vertices[tri[1]];
                    let v2 = p.vertices[tri[2]];
                    vol += crate::math::dot(v0, cross(v1, v2)) / 6.0;
                }
            }
        }
        vol
    }

    #[test]
    fn primitives_have_positive_outward_volume() {
        assert!((signed_volume(&make_cube(2.0, 2.0, 2.0)) - 8.0).abs() < 1e-4);
        assert!(signed_volume(&make_sphere(1.0, 16, 12)) > 3.5);
        assert!(signed_volume(&make_cylinder(1.0, 1.0, 2.0, 24)) > 5.5);
        assert!(signed_volume(&make_cone(1.0, 2.0, 24)) > 1.8);
        assert!(signed_volume(&make_pyramid(2.0, 3.0, 4)) > 3.5);
        assert!(signed_volume(&make_capsule(0.5, 1.0, 16, 6)) > 1.0);
        assert!(signed_volume(&make_torus(2.0, 0.5, 20, 12)) > 8.0);
    }

    #[test]
    fn color_and_negative_scale_keep_outward_winding() {
        let c = scale_mesh(&make_cube(2.0, 2.0, 2.0), -1.0, 1.0, 1.0);
        assert!(signed_volume(&c) > 7.9);
        assert_eq!(parse_color_str("#F5CD30").unwrap()[0].round() as i32, 1);
        assert!(parse_color_str("red").is_ok());
        assert!(parse_color_str("not_a_color").is_err());
    }
}
