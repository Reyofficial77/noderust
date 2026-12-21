//! Pure-Rust right-handed Y-up 3D math utilities (`Vec3`, `Quat`, `Mat4`).

use std::f32::consts::PI;

pub type Vec3 = [f32; 3];
pub type Quat = [f32; 4]; // [x, y, z, w]

#[inline]
pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub fn scale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub fn mul(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

#[inline]
pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub fn len_sq(a: Vec3) -> f32 {
    dot(a, a)
}

#[inline]
pub fn len(a: Vec3) -> f32 {
    len_sq(a).sqrt()
}

#[inline]
pub fn normalize(a: Vec3) -> Vec3 {
    let l = len(a);
    if l < 1e-12 {
        [0.0, 1.0, 0.0]
    } else {
        [a[0] / l, a[1] / l, a[2] / l]
    }
}

#[inline]
pub fn lerp(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
pub fn smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[inline]
pub fn deg_to_rad(deg: f32) -> f32 {
    deg * PI / 180.0
}

#[inline]
pub fn rad_to_deg(rad: f32) -> f32 {
    rad * 180.0 / PI
}

/// Shortest distance from point `p` to line segment `a -> b`.
pub fn point_segment_distance(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = sub(b, a);
    let denom = len_sq(ab);
    if denom < 1e-12 {
        return len(sub(p, a));
    }
    let t = (dot(sub(p, a), ab) / denom).clamp(0.0, 1.0);
    let proj = add(a, scale(ab, t));
    len(sub(p, proj))
}

#[inline]
pub fn quat_mul(a: Quat, b: Quat) -> Quat {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

#[inline]
pub fn quat_normalize(q: Quat) -> Quat {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l < 1e-12 {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        [q[0] / l, q[1] / l, q[2] / l, q[3] / l]
    }
}

/// Euler angles in degrees applied in `Rx -> Ry -> Rz` order (`Rz * Ry * Rx`).
pub fn quat_from_euler_deg(rot_deg: Vec3) -> Quat {
    let hx = deg_to_rad(rot_deg[0]) * 0.5;
    let hy = deg_to_rad(rot_deg[1]) * 0.5;
    let hz = deg_to_rad(rot_deg[2]) * 0.5;
    let qx = [hx.sin(), 0.0, 0.0, hx.cos()];
    let qy = [0.0, hy.sin(), 0.0, hy.cos()];
    let qz = [0.0, 0.0, hz.sin(), hz.cos()];
    quat_normalize(quat_mul(qz, quat_mul(qy, qx)))
}

pub fn quat_slerp(a: Quat, mut b: Quat, t: f32) -> Quat {
    let mut cos_half = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if cos_half < 0.0 {
        cos_half = -cos_half;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    if cos_half > 0.9995 {
        return quat_normalize([
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ]);
    }
    let half_theta = cos_half.clamp(-1.0, 1.0).acos();
    let sin_half = (1.0 - cos_half * cos_half).max(0.0).sqrt();
    if sin_half.abs() < 1e-6 {
        return a;
    }
    let ra = ((1.0 - t) * half_theta).sin() / sin_half;
    let rb = (t * half_theta).sin() / sin_half;
    quat_normalize([
        a[0] * ra + b[0] * rb,
        a[1] * ra + b[1] * rb,
        a[2] * ra + b[2] * rb,
        a[3] * ra + b[3] * rb,
    ])
}

/// Column-major 4x4 transformation matrix (compatible with glTF `MAT4`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat4 {
    pub m: [f32; 16],
}

impl Mat4 {
    pub const fn identity() -> Self {
        Self {
            m: [
                1.0, 0.0, 0.0, 0.0, // col 0
                0.0, 1.0, 0.0, 0.0, // col 1
                0.0, 0.0, 1.0, 0.0, // col 2
                0.0, 0.0, 0.0, 1.0, // col 3
            ],
        }
    }

    pub fn from_trs(position: Vec3, rotation_deg: Vec3, s: Vec3) -> Self {
        let q = quat_from_euler_deg(rotation_deg);
        let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
        let x2 = x + x;
        let y2 = y + y;
        let z2 = z + z;
        let xx = x * x2;
        let xy = x * y2;
        let xz = x * z2;
        let yy = y * y2;
        let yz = y * z2;
        let zz = z * z2;
        let wx = w * x2;
        let wy = w * y2;
        let wz = w * z2;

        Self {
            m: [
                (1.0 - (yy + zz)) * s[0],
                (xy + wz) * s[0],
                (xz - wy) * s[0],
                0.0,
                (xy - wz) * s[1],
                (1.0 - (xx + zz)) * s[1],
                (yz + wx) * s[1],
                0.0,
                (xz + wy) * s[2],
                (yz - wx) * s[2],
                (1.0 - (xx + yy)) * s[2],
                0.0,
                position[0],
                position[1],
                position[2],
                1.0,
            ],
        }
    }

    pub fn mul_mat4(self, rhs: Mat4) -> Mat4 {
        let mut out = [0.0f32; 16];
        for col in 0..4 {
            for row in 0..4 {
                out[col * 4 + row] = self.m[row] * rhs.m[col * 4]
                    + self.m[4 + row] * rhs.m[col * 4 + 1]
                    + self.m[8 + row] * rhs.m[col * 4 + 2]
                    + self.m[12 + row] * rhs.m[col * 4 + 3];
            }
        }
        Mat4 { m: out }
    }

    pub fn transform_point(self, p: Vec3) -> Vec3 {
        let m = &self.m;
        let x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
        let y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
        let z = m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14];
        let w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
        if (w - 1.0).abs() > 1e-6 && w.abs() > 1e-8 {
            [x / w, y / w, z / w]
        } else {
            [x, y, z]
        }
    }

    pub fn transform_dir(self, d: Vec3) -> Vec3 {
        let m = &self.m;
        [
            m[0] * d[0] + m[4] * d[1] + m[8] * d[2],
            m[1] * d[0] + m[5] * d[1] + m[9] * d[2],
            m[2] * d[0] + m[6] * d[1] + m[10] * d[2],
        ]
    }

    pub fn inverse(self) -> Option<Mat4> {
        let m = &self.m;
        let mut inv = [0.0f32; 16];

        inv[0] = m[5] * m[10] * m[15] - m[5] * m[11] * m[14] - m[9] * m[6] * m[15]
            + m[9] * m[7] * m[14]
            + m[13] * m[6] * m[11]
            - m[13] * m[7] * m[10];
        inv[4] = -m[4] * m[10] * m[15] + m[4] * m[11] * m[14] + m[8] * m[6] * m[15]
            - m[8] * m[7] * m[14]
            - m[12] * m[6] * m[11]
            + m[12] * m[7] * m[10];
        inv[8] = m[4] * m[9] * m[15] - m[4] * m[11] * m[13] - m[8] * m[5] * m[15]
            + m[8] * m[7] * m[13]
            + m[12] * m[5] * m[11]
            - m[12] * m[7] * m[9];
        inv[12] = -m[4] * m[9] * m[14] + m[4] * m[10] * m[13] + m[8] * m[5] * m[14]
            - m[8] * m[6] * m[13]
            - m[12] * m[5] * m[10]
            + m[12] * m[6] * m[9];
        inv[1] = -m[1] * m[10] * m[15] + m[1] * m[11] * m[14] + m[9] * m[2] * m[15]
            - m[9] * m[3] * m[14]
            - m[13] * m[2] * m[11]
            + m[13] * m[3] * m[10];
        inv[5] = m[0] * m[10] * m[15] - m[0] * m[11] * m[14] - m[8] * m[2] * m[15]
            + m[8] * m[3] * m[14]
            + m[12] * m[2] * m[11]
            - m[12] * m[3] * m[10];
        inv[9] = -m[0] * m[9] * m[15] + m[0] * m[11] * m[13] + m[8] * m[1] * m[15]
            - m[8] * m[3] * m[13]
            - m[12] * m[1] * m[11]
            + m[12] * m[3] * m[9];
        inv[13] = m[0] * m[9] * m[14] - m[0] * m[10] * m[13] - m[8] * m[1] * m[14]
            + m[8] * m[2] * m[13]
            + m[12] * m[1] * m[10]
            - m[12] * m[2] * m[9];
        inv[2] = m[1] * m[6] * m[15] - m[1] * m[7] * m[14] - m[5] * m[2] * m[15]
            + m[5] * m[3] * m[14]
            + m[13] * m[2] * m[7]
            - m[13] * m[3] * m[6];
        inv[6] = -m[0] * m[6] * m[15] + m[0] * m[7] * m[14] + m[4] * m[2] * m[15]
            - m[4] * m[3] * m[14]
            - m[12] * m[2] * m[7]
            + m[12] * m[3] * m[6];
        inv[10] = m[0] * m[5] * m[15] - m[0] * m[7] * m[13] - m[4] * m[1] * m[15]
            + m[4] * m[3] * m[13]
            + m[12] * m[1] * m[7]
            - m[12] * m[3] * m[5];
        inv[14] = -m[0] * m[5] * m[14] + m[0] * m[6] * m[13] + m[4] * m[1] * m[14]
            - m[4] * m[2] * m[13]
            - m[12] * m[1] * m[6]
            + m[12] * m[2] * m[5];
        inv[3] = -m[1] * m[6] * m[11] + m[1] * m[7] * m[10] + m[5] * m[2] * m[11]
            - m[5] * m[3] * m[10]
            - m[9] * m[2] * m[7]
            + m[9] * m[3] * m[6];
        inv[7] = m[0] * m[6] * m[11] - m[0] * m[7] * m[10] - m[4] * m[2] * m[11]
            + m[4] * m[3] * m[10]
            + m[8] * m[2] * m[7]
            - m[8] * m[3] * m[6];
        inv[11] = -m[0] * m[5] * m[11] + m[0] * m[7] * m[9] + m[4] * m[1] * m[11]
            - m[4] * m[3] * m[9]
            - m[8] * m[1] * m[7]
            + m[8] * m[3] * m[5];
        inv[15] = m[0] * m[5] * m[10] - m[0] * m[6] * m[9] - m[4] * m[1] * m[10]
            + m[4] * m[2] * m[9]
            + m[8] * m[1] * m[6]
            - m[8] * m[2] * m[5];

        let det = m[0] * inv[0] + m[1] * inv[4] + m[2] * inv[8] + m[3] * inv[12];
        if det.abs() < 1e-12 {
            return None;
        }
        let inv_det = 1.0 / det;
        for v in &mut inv {
            *v *= inv_det;
        }
        Some(Mat4 { m: inv })
    }
}

#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
pub fn linear_to_srgb(c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.003_130_8 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mat4_trs_and_inverse_roundtrip() {
        let t = Mat4::from_trs([2.0, -3.0, 5.0], [15.0, 45.0, -20.0], [1.5, 2.0, 0.5]);
        let inv = t.inverse().expect("invertible");
        let p = [1.0, 2.0, 3.0];
        let back = inv.transform_point(t.transform_point(p));
        for i in 0..3 {
            assert!((back[i] - p[i]).abs() < 1e-4, "mismatch axis {i}: {back:?} vs {p:?}");
        }
    }

    #[test]
    fn quat_euler_rotates_plus_x_to_minus_z_around_y90() {
        let m = Mat4::from_trs([0.0; 3], [0.0, 90.0, 0.0], [1.0; 3]);
        let out = m.transform_dir([1.0, 0.0, 0.0]);
        assert!(out[0].abs() < 1e-5);
        assert!(out[1].abs() < 1e-5);
        assert!((out[2] + 1.0).abs() < 1e-5);
    }
}
