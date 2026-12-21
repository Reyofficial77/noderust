//! Hierarchical skeleton rigging, automatic vertex skinning, and CPU Linear Blend Skinning (LBS).

use crate::math::{add, point_segment_distance, scale, Mat4, Vec3};
use crate::mesh::{Mesh, SkinBinding};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn default_scale() -> Vec3 {
    [1.0, 1.0, 1.0]
}

fn default_bone_len() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bone {
    pub name: String,
    #[serde(default)]
    pub parent: Option<usize>,
    #[serde(default)]
    pub rest_position: Vec3,
    #[serde(default)]
    pub rest_rotation: Vec3,
    #[serde(default = "default_scale")]
    pub rest_scale: Vec3,
    #[serde(default = "default_bone_len")]
    pub length: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BonePose {
    pub position: Option<Vec3>,
    pub rotation: Option<Vec3>,
    pub scale: Option<Vec3>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rig {
    pub name: String,
    #[serde(default)]
    pub bones: Vec<Bone>,
}

impl Rig {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            bones: Vec::new(),
        }
    }

    pub fn bone_index(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    pub fn add_bone(
        &mut self,
        name: impl Into<String>,
        parent_name: Option<&str>,
        rest_position: Vec3,
        length: f32,
    ) -> Result<usize, String> {
        let name = name.into();
        if self.bone_index(&name).is_some() {
            return Err(format!("Bone '{}' already exists in rig '{}'", name, self.name));
        }
        let parent = match parent_name {
            Some(p) if !p.trim().is_empty() => Some(
                self.bone_index(p)
                    .ok_or_else(|| format!("Parent bone '{}' not found in rig '{}'", p, self.name))?,
            ),
            _ => None,
        };
        let idx = self.bones.len();
        self.bones.push(Bone {
            name,
            parent,
            rest_position,
            rest_rotation: [0.0; 3],
            rest_scale: [1.0; 3],
            length: length.max(0.05),
        });
        Ok(idx)
    }

    pub fn world_rest_matrices(&self) -> Vec<Mat4> {
        let mut world = vec![Mat4::identity(); self.bones.len()];
        for (i, bone) in self.bones.iter().enumerate() {
            let local = Mat4::from_trs(bone.rest_position, bone.rest_rotation, bone.rest_scale);
            world[i] = match bone.parent {
                Some(p) if p < i => world[p].mul_mat4(local),
                _ => local,
            };
        }
        world
    }

    pub fn inverse_bind_matrices(&self) -> Vec<Mat4> {
        self.world_rest_matrices()
            .into_iter()
            .map(|m| m.inverse().unwrap_or_else(Mat4::identity))
            .collect()
    }

    pub fn world_pose_matrices(&self, pose: &HashMap<String, BonePose>) -> Vec<Mat4> {
        let mut world = vec![Mat4::identity(); self.bones.len()];
        for (i, bone) in self.bones.iter().enumerate() {
            let ov = pose.get(&bone.name);
            let pos = ov
                .and_then(|p| p.position)
                .map(|delta| add(bone.rest_position, delta))
                .unwrap_or(bone.rest_position);
            let rot = ov
                .and_then(|p| p.rotation)
                .map(|delta| add(bone.rest_rotation, delta))
                .unwrap_or(bone.rest_rotation);
            let scl = ov.and_then(|p| p.scale).unwrap_or(bone.rest_scale);
            let local = Mat4::from_trs(pos, rot, scl);
            world[i] = match bone.parent {
                Some(p) if p < i => world[p].mul_mat4(local),
                _ => local,
            };
        }
        world
    }
}

/// Automatically binds every vertex in `mesh` to the top-4 nearest bones using inverse-distance-squared falloff.
pub fn auto_skin_mesh(mesh: &Mesh, rig: &Rig) -> Mesh {
    if rig.bones.is_empty() {
        return mesh.clone();
    }
    let world_rest = rig.world_rest_matrices();
    let segments: Vec<(Vec3, Vec3)> = rig
        .bones
        .iter()
        .enumerate()
        .map(|(i, bone)| {
            let m = world_rest[i];
            let head = m.transform_point([0.0, 0.0, 0.0]);
            let tail = m.transform_point([0.0, bone.length, 0.0]);
            (head, tail)
        })
        .collect();

    let mut out = mesh.clone();
    for part in &mut out.parts {
        let mut skin = Vec::with_capacity(part.vertices.len());
        for &v in &part.vertices {
            let mut influences: Vec<(u16, f32)> = segments
                .iter()
                .enumerate()
                .map(|(j, &(a, b))| {
                    let dist = point_segment_distance(v, a, b).max(0.02);
                    let w = 1.0 / (dist * dist);
                    (j as u16, w)
                })
                .collect();
            influences.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            influences.truncate(4);

            let mut joints = [0u16; 4];
            let mut weights = [0.0f32; 4];
            let sum: f32 = influences.iter().map(|x| x.1).sum();
            let norm = if sum > 1e-8 { 1.0 / sum } else { 0.0 };
            for (slot, &(j, w)) in influences.iter().enumerate() {
                joints[slot] = j;
                weights[slot] = w * norm;
            }
            skin.push(SkinBinding { joints, weights });
        }
        part.skin = skin;
    }
    out
}

/// CPU Linear Blend Skinning (LBS) deforming all skinned vertices of `mesh` by `rig` + `pose`.
pub fn deform_mesh(mesh: &Mesh, rig: &Rig, pose: &HashMap<String, BonePose>) -> Mesh {
    if rig.bones.is_empty() || pose.is_empty() {
        return mesh.clone();
    }
    let inv_bind = rig.inverse_bind_matrices();
    let world_pose = rig.world_pose_matrices(pose);
    let skin_mats: Vec<Mat4> = world_pose
        .iter()
        .zip(inv_bind.iter())
        .map(|(wp, ib)| wp.mul_mat4(*ib))
        .collect();

    let mut out = mesh.clone();
    for part in &mut out.parts {
        if part.skin.len() != part.vertices.len() {
            continue;
        }
        for (idx, v) in part.vertices.iter_mut().enumerate() {
            let binding = part.skin[idx];
            let mut blended = [0.0f32; 3];
            let mut total_w = 0.0f32;
            for k in 0..4 {
                let w = binding.weights[k];
                let j = binding.joints[k] as usize;
                if w > 1e-6 && j < skin_mats.len() {
                    let tp = skin_mats[j].transform_point(*v);
                    blended = add(blended, scale(tp, w));
                    total_w += w;
                }
            }
            if total_w > 1e-6 {
                *v = scale(blended, 1.0 / total_w);
            }
        }
        part.recompute_normals();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{make_cube, move_mesh};

    #[test]
    fn auto_skin_weights_sum_to_one_and_deform_moves_vertices() {
        let mut rig = Rig::new("arm");
        rig.add_bone("root", None, [0.0, 0.0, 0.0], 1.0).unwrap();
        rig.add_bone("tip", Some("root"), [0.0, 1.0, 0.0], 1.0).unwrap();

        let mesh = move_mesh(&make_cube(0.4, 2.0, 0.4), 0.0, 1.0, 0.0);
        let skinned = auto_skin_mesh(&mesh, &rig);
        for binding in &skinned.parts[0].skin {
            let s: f32 = binding.weights.iter().sum();
            assert!((s - 1.0).abs() < 1e-4, "weights should sum to 1, got {s}");
        }

        let mut pose = HashMap::new();
        pose.insert(
            "tip".to_string(),
            BonePose {
                position: None,
                rotation: Some([0.0, 0.0, 90.0]),
                scale: None,
            },
        );
        let deformed = deform_mesh(&skinned, &rig, &pose);
        let orig_max_x = skinned.bounds().1[0];
        let def_min_x = deformed.bounds().0[0];
        assert!(def_min_x < orig_max_x - 0.3, "bending tip bone should displace upper vertices");
    }
}
