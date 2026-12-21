//! Keyframe animation tracks, clips, pose sampling, and multi-shot film sequences.

use crate::math::{lerp, smoothstep, Vec3};
use crate::rig::BonePose;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Interpolation {
    Step,
    #[default]
    Linear,
    Smooth,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TrackProperty {
    Position,
    Rotation,
    Scale,
    CameraFov,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Keyframe {
    pub time: f32,
    pub value: Vec3,
    #[serde(default)]
    pub interpolation: Interpolation,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimationTrack {
    pub target: String,
    pub property: TrackProperty,
    #[serde(default)]
    pub keyframes: Vec<Keyframe>,
}

fn default_fps() -> f32 {
    30.0
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimationClip {
    pub name: String,
    #[serde(default = "default_fps")]
    pub fps: f32,
    pub duration: f32,
    #[serde(default = "default_true")]
    pub looping: bool,
    #[serde(default)]
    pub tracks: Vec<AnimationTrack>,
}

impl AnimationClip {
    pub fn new(name: impl Into<String>, fps: f32, duration: f32, looping: bool) -> Self {
        Self {
            name: name.into(),
            fps: fps.max(1.0),
            duration: duration.max(0.01),
            looping,
            tracks: Vec::new(),
        }
    }

    pub fn add_keyframe(
        &mut self,
        target: &str,
        property: TrackProperty,
        time: f32,
        value: Vec3,
        interpolation: Interpolation,
    ) {
        if time > self.duration {
            self.duration = time;
        }
        let kf = Keyframe {
            time: time.max(0.0),
            value,
            interpolation,
        };
        if let Some(track) = self
            .tracks
            .iter_mut()
            .find(|t| t.target == target && t.property == property)
        {
            track.keyframes.push(kf);
            track
                .keyframes
                .sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
        } else {
            self.tracks.push(AnimationTrack {
                target: target.to_string(),
                property,
                keyframes: vec![kf],
            });
        }
    }
}

pub fn sample_track(track: &AnimationTrack, time: f32) -> Vec3 {
    if track.keyframes.is_empty() {
        return match track.property {
            TrackProperty::Scale => [1.0, 1.0, 1.0],
            _ => [0.0, 0.0, 0.0],
        };
    }
    if time <= track.keyframes[0].time || track.keyframes.len() == 1 {
        return track.keyframes[0].value;
    }
    let last = &track.keyframes[track.keyframes.len() - 1];
    if time >= last.time {
        return last.value;
    }
    for win in track.keyframes.windows(2) {
        let a = &win[0];
        let b = &win[1];
        if time >= a.time && time <= b.time {
            let span = (b.time - a.time).max(1e-6);
            let raw_t = ((time - a.time) / span).clamp(0.0, 1.0);
            return match a.interpolation {
                Interpolation::Step => a.value,
                Interpolation::Linear => lerp(a.value, b.value, raw_t),
                Interpolation::Smooth => lerp(a.value, b.value, smoothstep(raw_t)),
            };
        }
    }
    last.value
}

fn wrap_clip_time(clip: &AnimationClip, time: f32) -> f32 {
    if clip.duration <= 0.0 {
        return 0.0;
    }
    if clip.looping {
        let t = time % clip.duration;
        if t < 0.0 {
            t + clip.duration
        } else {
            t
        }
    } else {
        time.clamp(0.0, clip.duration)
    }
}

pub fn sample_clip_pose(clip: &AnimationClip, time: f32) -> HashMap<String, BonePose> {
    let t = wrap_clip_time(clip, time);
    let mut pose: HashMap<String, BonePose> = HashMap::new();
    for track in &clip.tracks {
        let val = sample_track(track, t);
        let entry = pose.entry(track.target.clone()).or_default();
        match track.property {
            TrackProperty::Position => entry.position = Some(val),
            TrackProperty::Rotation => entry.rotation = Some(val),
            TrackProperty::Scale => entry.scale = Some(val),
            TrackProperty::CameraFov => {}
        }
    }
    pose
}

#[derive(Debug, Clone, Default)]
pub struct NodeTransformSample {
    pub position: Option<Vec3>,
    pub rotation: Option<Vec3>,
    pub scale: Option<Vec3>,
    pub fov: Option<f32>,
}

pub fn sample_clip_transforms(clip: &AnimationClip, time: f32) -> HashMap<String, NodeTransformSample> {
    let t = wrap_clip_time(clip, time);
    let mut map: HashMap<String, NodeTransformSample> = HashMap::new();
    for track in &clip.tracks {
        let val = sample_track(track, t);
        let entry = map.entry(track.target.clone()).or_default();
        match track.property {
            TrackProperty::Position => entry.position = Some(val),
            TrackProperty::Rotation => entry.rotation = Some(val),
            TrackProperty::Scale => entry.scale = Some(val),
            TrackProperty::CameraFov => entry.fov = Some(val[0]),
        }
    }
    map
}

fn default_film_fps() -> f32 {
    24.0
}

fn default_transition() -> String {
    "cut".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FilmShot {
    pub name: String,
    pub camera: String,
    pub start_time: f32,
    pub end_time: f32,
    #[serde(default = "default_transition")]
    pub transition: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FilmSequence {
    pub name: String,
    #[serde(default = "default_film_fps")]
    pub fps: f32,
    #[serde(default)]
    pub shots: Vec<FilmShot>,
}

impl FilmSequence {
    pub fn new(name: impl Into<String>, fps: f32) -> Self {
        Self {
            name: name.into(),
            fps: fps.max(1.0),
            shots: Vec::new(),
        }
    }

    pub fn add_shot(
        &mut self,
        name: impl Into<String>,
        camera: impl Into<String>,
        start_time: f32,
        end_time: f32,
        transition: impl Into<String>,
    ) {
        self.shots.push(FilmShot {
            name: name.into(),
            camera: camera.into(),
            start_time: start_time.max(0.0),
            end_time: end_time.max(start_time.max(0.0) + 0.01),
            transition: transition.into(),
        });
        self.shots.sort_by(|a, b| {
            a.start_time
                .partial_cmp(&b.start_time)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    pub fn active_shot_at(&self, time: f32) -> Option<&FilmShot> {
        self.shots
            .iter()
            .find(|s| time >= s.start_time && time < s.end_time)
            .or_else(|| self.shots.last().filter(|s| (time - s.end_time).abs() < 1e-4))
    }

    pub fn total_duration(&self) -> f32 {
        self.shots
            .iter()
            .map(|s| s.end_time)
            .fold(0.0f32, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_sampling_interpolates_and_loops() {
        let mut clip = AnimationClip::new("wave", 30.0, 2.0, true);
        clip.add_keyframe("arm_r", TrackProperty::Rotation, 0.0, [0.0, 0.0, 0.0], Interpolation::Linear);
        clip.add_keyframe("arm_r", TrackProperty::Rotation, 1.0, [0.0, 0.0, 60.0], Interpolation::Linear);
        let p = sample_clip_pose(&clip, 0.5);
        let rot = p["arm_r"].rotation.unwrap();
        assert!((rot[2] - 30.0).abs() < 1e-4);

        // Looping wraps 2.5 -> 0.5
        let p2 = sample_clip_pose(&clip, 2.5);
        assert!((p2["arm_r"].rotation.unwrap()[2] - 30.0).abs() < 1e-4);
    }

    #[test]
    fn film_sequence_selects_active_shot() {
        let mut film = FilmSequence::new("intro", 24.0);
        film.add_shot("Wide", "cam_wide", 0.0, 3.0, "cut");
        film.add_shot("Close", "cam_close", 3.0, 6.0, "fade");
        assert_eq!(film.total_duration(), 6.0);
        assert_eq!(film.active_shot_at(1.2).unwrap().camera, "cam_wide");
        assert_eq!(film.active_shot_at(4.0).unwrap().camera, "cam_close");
    }
}
