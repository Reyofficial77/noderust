//! 3D Game World entities, cameras, lights, AABB collisions, and rigid-body physics stepper.

use crate::math::{add, scale, Vec3};
use serde::{Deserialize, Serialize};

fn default_scale() -> Vec3 {
    [1.0, 1.0, 1.0]
}

fn default_gravity() -> Vec3 {
    [0.0, -9.81, 0.0]
}

fn default_mass() -> f32 {
    1.0
}

fn default_fov() -> f32 {
    60.0
}

fn default_intensity() -> f32 {
    1.0
}

fn default_color_white() -> Vec3 {
    [1.0, 1.0, 1.0]
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum BodyType {
    #[default]
    Static,
    Dynamic,
    Kinematic,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ColliderAabb {
    pub half_extents: Vec3,
    #[serde(default)]
    pub offset: Vec3,
}

impl Default for ColliderAabb {
    fn default() -> Self {
        Self {
            half_extents: [0.5, 0.5, 0.5],
            offset: [0.0, 0.0, 0.0],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RigidBody {
    #[serde(default)]
    pub body_type: BodyType,
    #[serde(default = "default_mass")]
    pub mass: f32,
    #[serde(default)]
    pub velocity: Vec3,
    #[serde(default)]
    pub restitution: f32,
    #[serde(default = "default_true")]
    pub use_gravity: bool,
    #[serde(default)]
    pub grounded: bool,
}

impl Default for RigidBody {
    fn default() -> Self {
        Self {
            body_type: BodyType::Static,
            mass: 1.0,
            velocity: [0.0; 3],
            restitution: 0.1,
            use_gravity: true,
            grounded: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameEntity {
    pub name: String,
    #[serde(default)]
    pub mesh_name: Option<String>,
    #[serde(default)]
    pub rig_name: Option<String>,
    #[serde(default)]
    pub position: Vec3,
    #[serde(default)]
    pub rotation: Vec3,
    #[serde(default = "default_scale")]
    pub scale: Vec3,
    #[serde(default)]
    pub body: Option<RigidBody>,
    #[serde(default)]
    pub collider: Option<ColliderAabb>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CameraNode {
    pub name: String,
    #[serde(default)]
    pub position: Vec3,
    #[serde(default)]
    pub target: Vec3,
    #[serde(default = "default_fov")]
    pub fov_deg: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LightNode {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub position: Vec3,
    #[serde(default = "default_color_white")]
    pub color: Vec3,
    #[serde(default = "default_intensity")]
    pub intensity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameWorld {
    pub name: String,
    #[serde(default = "default_gravity")]
    pub gravity: Vec3,
    #[serde(default)]
    pub entities: Vec<GameEntity>,
    #[serde(default)]
    pub cameras: Vec<CameraNode>,
    #[serde(default)]
    pub lights: Vec<LightNode>,
    #[serde(default)]
    pub time: f32,
}

impl GameWorld {
    pub fn new(name: impl Into<String>, gravity_y: f32) -> Self {
        Self {
            name: name.into(),
            gravity: [0.0, gravity_y, 0.0],
            entities: Vec::new(),
            cameras: Vec::new(),
            lights: Vec::new(),
            time: 0.0,
        }
    }

    pub fn entity_mut(&mut self, name: &str) -> Option<&mut GameEntity> {
        self.entities.iter_mut().find(|e| e.name == name)
    }

    pub fn entity(&self, name: &str) -> Option<&GameEntity> {
        self.entities.iter().find(|e| e.name == name)
    }

    /// Integrates gravity/velocity for Dynamic bodies and resolves AABB collisions against Static bodies.
    pub fn step_physics(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let g = self.gravity;

        // 1. Integrate dynamic bodies
        for ent in &mut self.entities {
            if let Some(ref mut body) = ent.body {
                if body.body_type == BodyType::Dynamic {
                    body.grounded = false;
                    if body.use_gravity {
                        body.velocity = add(body.velocity, scale(g, dt));
                    }
                    ent.position = add(ent.position, scale(body.velocity, dt));
                }
            }
        }

        // 2. Snapshot static colliders
        let statics: Vec<(usize, Vec3, Vec3)> = self
            .entities
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let is_static = e
                    .body
                    .as_ref()
                    .map(|b| b.body_type == BodyType::Static)
                    .unwrap_or(true);
                if !is_static {
                    return None;
                }
                let col = e.collider.as_ref()?;
                let center = add(e.position, col.offset);
                let he = [
                    col.half_extents[0] * e.scale[0].abs(),
                    col.half_extents[1] * e.scale[1].abs(),
                    col.half_extents[2] * e.scale[2].abs(),
                ];
                Some((i, center, he))
            })
            .collect();

        // 3. Resolve dynamic vs static AABBs along minimum penetration axis
        for (i, e) in self.entities.iter_mut().enumerate() {
            let Some(ref mut body) = e.body else { continue };
            if body.body_type != BodyType::Dynamic {
                continue;
            }
            let Some(ref col) = e.collider else { continue };
            let d_he = [
                col.half_extents[0] * e.scale[0].abs(),
                col.half_extents[1] * e.scale[1].abs(),
                col.half_extents[2] * e.scale[2].abs(),
            ];
            let mut cur_center = add(e.position, col.offset);
            let restitution = body.restitution.clamp(0.0, 1.0);

            for &(si, s_center, s_he) in &statics {
                if si == i {
                    continue;
                }
                let dx = cur_center[0] - s_center[0];
                let dy = cur_center[1] - s_center[1];
                let dz = cur_center[2] - s_center[2];
                let px = (d_he[0] + s_he[0]) - dx.abs();
                let py = (d_he[1] + s_he[1]) - dy.abs();
                let pz = (d_he[2] + s_he[2]) - dz.abs();
                if px > 0.0 && py > 0.0 && pz > 0.0 {
                    if py <= px && py <= pz {
                        let dir = if dy >= 0.0 { 1.0 } else { -1.0 };
                        e.position[1] += dir * py;
                        cur_center[1] += dir * py;
                        if dir > 0.0 && body.velocity[1] <= 0.0 {
                            body.grounded = true;
                        }
                        if body.velocity[1] * dir < 0.0 {
                            let bounce = -body.velocity[1] * restitution;
                            body.velocity[1] = if bounce.abs() < 0.25 { 0.0 } else { bounce };
                        }
                    } else if px <= pz {
                        let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                        e.position[0] += dir * px;
                        cur_center[0] += dir * px;
                        if body.velocity[0] * dir < 0.0 {
                            body.velocity[0] = -body.velocity[0] * restitution;
                        }
                    } else {
                        let dir = if dz >= 0.0 { 1.0 } else { -1.0 };
                        e.position[2] += dir * pz;
                        cur_center[2] += dir * pz;
                        if body.velocity[2] * dir < 0.0 {
                            body.velocity[2] = -body.velocity[2] * restitution;
                        }
                    }
                }
            }
        }

        self.time += dt;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_crate_falls_and_lands_on_static_floor() {
        let mut world = GameWorld::new("arena", -9.81);
        world.entities.push(GameEntity {
            name: "floor".to_string(),
            mesh_name: Some("floor".to_string()),
            rig_name: None,
            position: [0.0, -0.5, 0.0],
            rotation: [0.0; 3],
            scale: [1.0; 3],
            body: Some(RigidBody {
                body_type: BodyType::Static,
                ..Default::default()
            }),
            collider: Some(ColliderAabb {
                half_extents: [10.0, 0.5, 10.0],
                offset: [0.0; 3],
            }),
            tags: vec![],
        });
        world.entities.push(GameEntity {
            name: "crate".to_string(),
            mesh_name: Some("crate".to_string()),
            rig_name: None,
            position: [0.0, 3.0, 0.0],
            rotation: [0.0; 3],
            scale: [1.0; 3],
            body: Some(RigidBody {
                body_type: BodyType::Dynamic,
                restitution: 0.0,
                ..Default::default()
            }),
            collider: Some(ColliderAabb {
                half_extents: [0.5, 0.5, 0.5],
                offset: [0.0; 3],
            }),
            tags: vec![],
        });

        for _ in 0..120 {
            world.step_physics(1.0 / 60.0);
        }
        let crate_ent = world.entity("crate").unwrap();
        assert!((crate_ent.position[1] - 0.5).abs() < 0.05, "y={}", crate_ent.position[1]);
        assert!(crate_ent.body.as_ref().unwrap().grounded);
    }
}
