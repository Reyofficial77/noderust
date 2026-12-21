//! `nodest-format`: Core 3D geometry, rigging, animation/film, game world, and `.nodest` asset format.

pub mod animation;
pub mod exporters;
pub mod importers;
pub mod math;
pub mod mesh;
pub mod rig;
pub mod scene;

pub use animation::{
    sample_clip_pose, sample_clip_transforms, sample_track, AnimationClip, AnimationTrack,
    FilmSequence, FilmShot, Interpolation, Keyframe, TrackProperty,
};
pub use exporters::{build_gltf_embedded, build_gltf_glb, export_document};
pub use importers::{convert_asset, detect_nodelang_dir, find_python_bin, import_asset};
pub use math::Mat4;
pub use mesh::{
    color_mesh, make_capsule, make_cone, make_cube, make_cylinder, make_plane, make_pyramid,
    make_sphere, make_torus, material_mesh, merge_meshes, move_mesh, parse_color_str, rename_mesh,
    rotate_mesh, scale_mesh, Mesh, MeshPart, SkinBinding,
};
pub use rig::{auto_skin_mesh, deform_mesh, Bone, BonePose, Rig};
pub use scene::{BodyType, CameraNode, ColliderAabb, GameEntity, GameWorld, LightNode, RigidBody};

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const NODEST_VERSION: u32 = 1;

fn default_format() -> String {
    "nodest".to_string()
}

fn default_version() -> u32 {
    NODEST_VERSION
}

fn default_generator() -> String {
    "node-rust 0.1.0".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NodestMetadata {
    #[serde(default = "default_generator")]
    pub generator: String,
    #[serde(default)]
    pub source_file: Option<String>,
    #[serde(default)]
    pub source_format: Option<String>,
}

impl Default for NodestMetadata {
    fn default() -> Self {
        Self {
            generator: default_generator(),
            source_file: None,
            source_format: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NodestDocument {
    #[serde(default = "default_format")]
    pub format: String,
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub metadata: NodestMetadata,
    #[serde(default)]
    pub meshes: Vec<MeshPart>,
    #[serde(default)]
    pub rigs: Vec<Rig>,
    #[serde(default)]
    pub animations: Vec<AnimationClip>,
    #[serde(default)]
    pub films: Vec<FilmSequence>,
    #[serde(default)]
    pub world: Option<GameWorld>,
}

impl Default for NodestDocument {
    fn default() -> Self {
        Self {
            format: default_format(),
            version: default_version(),
            metadata: NodestMetadata::default(),
            meshes: Vec::new(),
            rigs: Vec::new(),
            animations: Vec::new(),
            films: Vec::new(),
            world: None,
        }
    }
}

impl NodestDocument {
    pub fn from_mesh(mesh: Mesh) -> Self {
        Self {
            meshes: mesh.parts,
            ..Default::default()
        }
    }

    pub fn to_mesh(&self) -> Mesh {
        Mesh {
            parts: self.meshes.clone(),
        }
    }

    pub fn total_vertices(&self) -> usize {
        self.meshes.iter().map(|p| p.vertices.len()).sum()
    }

    pub fn total_faces(&self) -> usize {
        self.meshes.iter().map(|p| p.faces.len()).sum()
    }

    pub fn save_nodest(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
            }
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize .nodest: {e}"))?;
        std::fs::write(path, format!("{json}\n"))
            .map_err(|e| format!("Failed to write '{}': {e}", path.display()))
    }

    pub fn load_nodest(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
        serde_json::from_str(&text)
            .map_err(|e| format!("Invalid .nodest file '{}': {e}", path.display()))
    }

    pub fn bake_posed_mesh(&self, clip_name: &str, time: f32) -> Result<Mesh, String> {
        let clip = self
            .animations
            .iter()
            .find(|c| c.name == clip_name)
            .ok_or_else(|| format!("Animation clip '{clip_name}' not found"))?;
        let mesh = self.to_mesh();
        let Some(rig) = self.rigs.first() else {
            return Ok(mesh);
        };
        let pose = sample_clip_pose(clip, time);
        Ok(deform_mesh(&mesh, rig, &pose))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodest_and_glb_roundtrip_with_rig_and_animation() {
        let mut rig = Rig::new("hero_rig");
        rig.add_bone("hips", None, [0.0, 0.0, 0.0], 1.0).unwrap();
        rig.add_bone("spine", Some("hips"), [0.0, 1.0, 0.0], 1.0).unwrap();
        let skinned = auto_skin_mesh(&move_mesh(&make_cube(1.0, 2.0, 1.0), 0.0, 1.0, 0.0), &rig);

        let mut clip = AnimationClip::new("wave", 30.0, 1.0, true);
        clip.add_keyframe("spine", TrackProperty::Rotation, 0.0, [0.0, 0.0, 0.0], Interpolation::Linear);
        clip.add_keyframe("spine", TrackProperty::Rotation, 1.0, [0.0, 0.0, 45.0], Interpolation::Linear);

        let doc = NodestDocument {
            meshes: skinned.parts,
            rigs: vec![rig],
            animations: vec![clip],
            ..Default::default()
        };

        let tmp = std::env::temp_dir().join("nodest_roundtrip_test");
        let _ = std::fs::create_dir_all(&tmp);
        let nodest_path = tmp.join("hero.nodest");
        let glb_path = tmp.join("hero.glb");

        doc.save_nodest(&nodest_path).unwrap();
        let loaded = NodestDocument::load_nodest(&nodest_path).unwrap();
        assert_eq!(loaded.format, "nodest");
        assert_eq!(loaded.rigs[0].bones.len(), 2);
        assert_eq!(loaded.animations[0].name, "wave");

        export_document(&doc, &glb_path).unwrap();
        let glb_bytes = std::fs::read(&glb_path).unwrap();
        assert_eq!(&glb_bytes[0..4], b"glTF");
        let reimported = import_asset(&glb_path, "glb").unwrap();
        assert_eq!(reimported.meshes.len(), 1);
        assert!(reimported.total_vertices() > 0);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
