use std::ops::Mul;

use glam::{Mat3, Quat, Vec3};

use crate::Vector3;
use crate::value::vector::flushed;

/// Roblox `CFrame`: a position and a rotation matrix.
///
/// Roblox names the rotation components `R00..R22` in row-major order, while
/// `glam::Mat3` stores columns. `RightVector` is the first column
/// `(R00, R10, R20)`, `UpVector` the second, and `LookVector` the negated
/// third (Roblox looks down -Z).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CFrame {
    pub position: Vec3,
    pub rotation: Mat3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationOrder {
    Xyz,
    Xzy,
    Yzx,
    Yxz,
    Zxy,
    Zyx,
}

impl RotationOrder {
    fn axes(self) -> [usize; 3] {
        match self {
            Self::Xyz => [0, 1, 2],
            Self::Xzy => [0, 2, 1],
            Self::Yzx => [1, 2, 0],
            Self::Yxz => [1, 0, 2],
            Self::Zxy => [2, 0, 1],
            Self::Zyx => [2, 1, 0],
        }
    }
}

impl Default for CFrame {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl CFrame {
    pub const IDENTITY: Self = Self {
        position: Vec3::ZERO,
        rotation: Mat3::IDENTITY,
    };

    /// `CFrame.new(x, y, z)`.
    pub const fn from_position(position: Vec3) -> Self {
        Self {
            position,
            rotation: Mat3::IDENTITY,
        }
    }

    /// `CFrame.new(x, y, z, R00, R01, R02, R10, R11, R12, R20, R21, R22)`.
    pub fn from_components(c: [f32; 12]) -> Self {
        Self {
            position: Vec3::new(c[0], c[1], c[2]),
            rotation: Mat3::from_cols(
                Vec3::new(c[3], c[6], c[9]),
                Vec3::new(c[4], c[7], c[10]),
                Vec3::new(c[5], c[8], c[11]),
            ),
        }
    }

    /// `CFrame:GetComponents()`: position, then rotation rows.
    pub fn components(&self) -> [f32; 12] {
        let r = self.rotation.transpose(); // columns of r are rows of self.rotation
        [
            self.position.x,
            self.position.y,
            self.position.z,
            r.x_axis.x,
            r.x_axis.y,
            r.x_axis.z,
            r.y_axis.x,
            r.y_axis.y,
            r.y_axis.z,
            r.z_axis.x,
            r.z_axis.y,
            r.z_axis.z,
        ]
    }

    /// `CFrame.Angles` / `CFrame.fromEulerAnglesXYZ`. Per Roblox's docs the
    /// rotations apply in Z, Y, X order, so the matrix is `Rx * Ry * Rz`.
    pub fn angles(rx: f32, ry: f32, rz: f32) -> Self {
        Self::from_euler_angles(RotationOrder::Xyz, rx, ry, rz)
    }

    pub fn from_euler_angles(order: RotationOrder, rx: f32, ry: f32, rz: f32) -> Self {
        let turn = |angle: f32| {
            let (sine, cosine) = f64::from(angle).sin_cos();
            (sine as f32, cosine as f32)
        };
        let (sx, cx) = turn(rx);
        let (sy, cy) = turn(ry);
        let (sz, cz) = turn(rz);
        let rows = match order {
            RotationOrder::Xyz => [
                [cy * cz, -cy * sz, sy],
                [sx * sy * cz + cx * sz, cx * cz - sx * sy * sz, -sx * cy],
                [sx * sz - cx * sy * cz, cx * sy * sz + sx * cz, cx * cy],
            ],
            RotationOrder::Xzy => [
                [cz * cy, -sz, cz * sy],
                [cx * sz * cy + sx * sy, cx * cz, cx * sz * sy - sx * cy],
                [sx * sz * cy - cx * sy, sx * cz, sx * sz * sy + cx * cy],
            ],
            RotationOrder::Yzx => [
                [cy * cz, sy * sx - cy * sz * cx, cy * sz * sx + sy * cx],
                [sz, cz * cx, -cz * sx],
                [-sy * cz, sy * sz * cx + cy * sx, cy * cx - sy * sz * sx],
            ],
            RotationOrder::Yxz => [
                [cy * cz + sy * sx * sz, sy * sx * cz - cy * sz, sy * cx],
                [cx * sz, cx * cz, -sx],
                [cy * sx * sz - sy * cz, cy * sx * cz + sy * sz, cy * cx],
            ],
            RotationOrder::Zxy => [
                [cz * cy - sz * sx * sy, -sz * cx, cz * sy + sz * sx * cy],
                [sz * cy + cz * sx * sy, cz * cx, sz * sy - cz * sx * cy],
                [-cx * sy, sx, cx * cy],
            ],
            RotationOrder::Zyx => [
                [cz * cy, cz * sy * sx - sz * cx, sz * sx + cz * sy * cx],
                [sz * cy, cz * cx + sz * sy * sx, sz * sy * cx - cz * sx],
                [-sy, cy * sx, cy * cx],
            ],
        };
        let column = |i: usize| Vec3::new(rows[0][i], rows[1][i], rows[2][i]);
        Self {
            position: Vec3::ZERO,
            rotation: Mat3::from_cols(column(0), column(1), column(2)),
        }
    }

    /// `CFrame:ToEulerAnglesXYZ()`, the inverse of [`CFrame::angles`].
    pub fn to_euler_angles_xyz(&self) -> (f32, f32, f32) {
        self.to_euler_angles(RotationOrder::Xyz)
    }

    /// The angles about X, Y and Z that turn in `order` to this rotation. Within
    /// 5e-7 of a pole the last angle of the order is 0 (Observed: Studio 0.751).
    pub fn to_euler_angles(&self, order: RotationOrder) -> (f32, f32, f32) {
        const POLE: f32 = 1.0 - 5e-7;
        let [first, middle, last] = order.axes();
        let sign = if (first + 1) % 3 == middle { 1.0 } else { -1.0 };
        let m = |row: usize, column: usize| self.rotation.col(column)[row];
        let atan2 = |y: f32, x: f32| f64::from(y).atan2(f64::from(x)) as f32;
        let sine = sign * m(first, last);
        let mut angles = [0.0; 3];
        if sine.abs() > POLE {
            angles[first] = atan2(m(middle, first) * 1.0_f32.copysign(sine), m(middle, middle));
            angles[middle] = std::f32::consts::FRAC_PI_2.copysign(sine);
        } else {
            angles[first] = atan2(-sign * m(middle, last), m(last, last));
            angles[middle] = f64::from(sine.clamp(-1.0, 1.0)).asin() as f32;
            angles[last] = atan2(-sign * m(first, middle), m(first, first));
        }
        (angles[0], angles[1], angles[2])
    }

    /// `CFrame.fromOrientation` / `CFrame.fromEulerAnglesYXZ`: the matrix is
    /// `Ry * Rx * Rz` (Confirmed: creator-docs BasePart.Orientation).
    pub fn from_orientation(rx: f32, ry: f32, rz: f32) -> Self {
        Self::from_euler_angles(RotationOrder::Yxz, rx, ry, rz)
    }

    /// `CFrame:ToOrientation()`, the inverse of [`CFrame::from_orientation`],
    /// as `(rx, ry, rz)` in radians.
    pub fn to_orientation(&self) -> (f32, f32, f32) {
        self.to_euler_angles(RotationOrder::Yxz)
    }

    /// `CFrame.lookAt(at, target, up)`. A look along `up` (within 5e-7 of
    /// it) turns by a fixed rule instead: right is `look × Y` when the look
    /// leans more along X than Y, else `look × X` (Observed in Studio 0.747:
    /// straight down gives right +Z and up +X, at 4.9e-7 off vertical too,
    /// at 5e-7 the usual rule). A zero `up` or `target` at `at` gives NaN, as
    /// Studio's does.
    pub fn look_at(at: Vec3, target: Vec3, up: Vec3) -> Self {
        Self::facing(at, (target - at).normalize(), up)
    }

    /// `CFrame.lookAlong(at, direction, up)`: the direction is used as given,
    /// without first adding it to `at` (Observed: Studio 0.751).
    pub fn look_along(at: Vec3, direction: Vec3, up: Vec3) -> Self {
        Self::facing(at, Vector3(direction).unit().0, up)
    }

    fn facing(at: Vec3, look: Vec3, up: Vec3) -> Self {
        const PARALLEL: f32 = 5e-7;
        let across = look.cross(up.normalize());
        let right = if across.length() < PARALLEL {
            if look.x.abs() > look.y.abs() {
                look.cross(Vec3::Y)
            } else {
                look.cross(Vec3::X)
            }
        } else {
            across.normalize()
        };
        let up = right.cross(look);
        Self {
            position: at,
            rotation: Mat3::from_cols(right, up, -look),
        }
    }

    pub fn from_rotation_between(from: Vec3, to: Vec3) -> Self {
        const OPPOSITE: f32 = 1e-5;
        let (from, to) = (from.normalize(), to.normalize());
        let cosine = from.dot(to);
        let turn = if cosine < OPPOSITE - 1.0 {
            let side = if from.x.abs() <= from.y.abs() {
                Vec3::X
            } else {
                Vec3::Y
            };
            let axis = side.cross(from).normalize();
            Quat::from_xyzw(axis.x, axis.y, axis.z, 0.0)
        } else {
            let axis = from.cross(to);
            unit_turn(Quat::from_xyzw(axis.x, axis.y, axis.z, 1.0 + cosine))
        };
        Self {
            position: Vec3::ZERO,
            rotation: Mat3::from_quat(turn),
        }
    }

    pub fn angle_between(&self, other: &CFrame) -> f64 {
        let (a, b) = (self.rotation, other.rotation);
        let trace = a.x_axis.as_dvec3().dot(b.x_axis.as_dvec3())
            + a.y_axis.as_dvec3().dot(b.y_axis.as_dvec3())
            + a.z_axis.as_dvec3().dot(b.z_axis.as_dvec3());
        ((trace - 1.0) / 2.0).clamp(-1.0, 1.0).acos()
    }

    pub fn right_vector(&self) -> Vector3 {
        Vector3(self.rotation.x_axis)
    }

    pub fn up_vector(&self) -> Vector3 {
        Vector3(self.rotation.y_axis)
    }

    pub fn look_vector(&self) -> Vector3 {
        Vector3(-self.rotation.z_axis)
    }

    /// `CFrame:Inverse()`. Assumes an orthonormal rotation, as Roblox CFrames are.
    pub fn inverse(&self) -> Self {
        let rotation = self.rotation.transpose();
        Self {
            position: -fused_turn(rotation, self.position),
            rotation,
        }
    }

    /// `CFrame:PointToWorldSpace`, equivalent to `cf * v`.
    pub fn point_to_world_space(&self, point: Vector3) -> Vector3 {
        Vector3(self.position + self.rotation * point.0)
    }

    pub fn point_to_object_space(&self, point: Vector3) -> Vector3 {
        self.vector_to_object_space(Vector3(point.0 - self.position))
    }

    /// `CFrame:VectorToWorldSpace` (rotation only).
    pub fn vector_to_world_space(&self, v: Vector3) -> Vector3 {
        Vector3(self.rotation * v.0)
    }

    /// `CFrame:VectorToObjectSpace` (rotation only).
    pub fn vector_to_object_space(&self, v: Vector3) -> Vector3 {
        Vector3(fused_turn(self.rotation.transpose(), v.0))
    }

    /// `CFrame:ToObjectSpace(other)` = `self:Inverse() * other`.
    pub fn to_object_space(&self, other: CFrame) -> CFrame {
        self.inverse() * other
    }

    /// `CFrame:ToWorldSpace(other)` = `self * other`.
    pub fn to_world_space(&self, other: CFrame) -> CFrame {
        *self * other
    }

    /// `CFrame:Lerp`: position linearly, rotation spherically (Inference:
    /// not compared with Studio numerically). The rotation comes out
    /// orthonormal even from the slightly skewed ones places save: a scaled
    /// one would grow each time a tween's value is pivoted to.
    pub fn lerp(&self, goal: CFrame, alpha: f32) -> CFrame {
        let a = Quat::from_mat3(&self.rotation).normalize();
        let b = Quat::from_mat3(&goal.rotation).normalize();
        CFrame {
            position: self.position + (goal.position - self.position) * alpha,
            rotation: Mat3::from_quat(a.slerp(b, alpha).normalize()),
        }
    }

    /// What a part's CFrame becomes when written: itself, or, with a NaN
    /// or infinite number anywhere in it, upright a million studs down,
    /// below any `FallenPartsDestroyHeight`, which removes it if it's
    /// loose (observed in Studio 0.744 for CFrame, Position and Orientation
    /// writes; huge finite values are kept).
    pub fn written(self) -> CFrame {
        if self.is_finite() {
            self
        } else {
            CFrame::from_position(glam::Vec3::new(0.0, -1_000_000.0, 0.0))
        }
    }

    /// `CFrame:Orthonormalize()`: Gram-Schmidt over the right, up and back
    /// vectors in that order, so a mirrored rotation stays mirrored, and a
    /// zero or parallel axis gives NaN (Observed: Studio 0.751, every
    /// component bit for bit; the order of the operations matters).
    pub fn orthonormalize(&self) -> CFrame {
        let dot = |a: Vec3, b: Vec3| a.x * b.x + a.y * b.y + a.z * b.z;
        let unit = |v: Vec3| {
            let unit = v * (1.0 / dot(v, v).sqrt());
            if unit.is_nan() { Vec3::NAN } else { unit }
        };
        let Mat3 {
            x_axis,
            y_axis,
            z_axis,
        } = self.rotation;
        let right = unit(x_axis);
        let up = unit(y_axis - right * dot(right, y_axis));
        let back = unit(z_axis - (right * dot(right, z_axis) + up * dot(up, z_axis)));
        CFrame {
            position: self.position,
            rotation: Mat3::from_cols(right, up, back),
        }
    }

    /// The rotation a part or a bone's `Transform` stores: the one given
    /// while its axes are unit and square to within 1e-5, else
    /// [`CFrame::orthonormalize`]d (Observed: Studio 0.751 keeps an axis
    /// 4.8e-6 too long and cleans one 5.2e-6 too long). One that can't be
    /// cleaned is no rotation at all, as Studio's parts have it.
    pub fn rigid(self) -> CFrame {
        self.bone_rigid().or_unturned()
    }

    pub fn bone_rigid(self) -> CFrame {
        self.rigid_within(1e-5)
    }

    /// [`CFrame::rigid`] as a joint's `C0` and `C1` store it, which is
    /// stricter (Observed: Studio 0.751 keeps a squared length off by 4.8e-7
    /// and cleans one off by 7.2e-7), with NaN for one that can't be cleaned.
    pub fn joint_rigid(self) -> CFrame {
        self.rigid_within(5e-7)
    }

    fn rigid_within(self, tolerance: f32) -> CFrame {
        let Mat3 {
            x_axis: x,
            y_axis: y,
            z_axis: z,
        } = self.rotation;
        let near = |value: f32, target: f32| (value - target).abs() <= tolerance;
        let unit = [x, y, z].iter().all(|v| near(v.length_squared(), 1.0));
        if unit && near(x.dot(y), 0.0) && near(x.dot(z), 0.0) && near(y.dot(z), 0.0) {
            return self;
        }
        self.orthonormalize()
    }

    pub fn unit_quaternion(self) -> Quat {
        let m = self.rotation.transpose().to_cols_array_2d();
        let trace = m[0][0] + m[1][1] + m[2][2];
        let q = if trace > 0.0 {
            let root = (trace + 1.0).sqrt();
            let over = 0.5 / root;
            [
                (m[2][1] - m[1][2]) * over,
                (m[0][2] - m[2][0]) * over,
                (m[1][0] - m[0][1]) * over,
                root * 0.5,
            ]
        } else {
            let (i, j, k) = largest_diagonal(&m);
            let root = (m[i][i] - m[j][j] - m[k][k] + 1.0).sqrt();
            let over = 0.5 / root;
            let mut q = [0.0; 4];
            q[i] = root * 0.5;
            q[j] = (m[j][i] + m[i][j]) * over;
            q[k] = (m[k][i] + m[i][k]) * over;
            q[3] = (m[k][j] - m[j][k]) * over;
            q
        };
        unit_turn(Quat::from_array(q))
    }

    pub fn to_axis_angle(&self) -> (Vec3, f32) {
        let (axis, angle) = axis_angle(self.rotation);
        if axis == Vec3::ZERO {
            (Vec3::X, angle)
        } else {
            (axis, angle)
        }
    }

    pub fn through_quaternion(self) -> CFrame {
        CFrame {
            position: self.position,
            rotation: Mat3::from_quat(self.unit_quaternion()),
        }
    }

    pub fn through_rotation_vector(self) -> CFrame {
        CFrame {
            position: self.position,
            rotation: turned_by(rotation_vector(self.rotation)),
        }
    }

    /// The rotation an attachment stores: its right and up vectors made
    /// unit and square, and the back vector they give, whatever the one
    /// given (Observed: Studio 0.751, bit for bit).
    pub fn from_right_and_up(self) -> CFrame {
        let right = self.rotation.x_axis.normalize();
        let up = (self.rotation.y_axis - right * right.dot(self.rotation.y_axis)).normalize();
        CFrame {
            position: self.position,
            rotation: Mat3::from_cols(right, up, right.cross(up)),
        }
        .or_unturned()
    }

    pub fn is_finite(self) -> bool {
        self.position.is_finite() && self.rotation.is_finite()
    }

    pub fn or_unturned(self) -> CFrame {
        if self.rotation.is_finite() {
            self
        } else {
            CFrame::from_position(self.position)
        }
    }

    /// Half the size of the world-axis-aligned box around a box of
    /// `size` placed at this CFrame.
    pub fn box_reach(&self, size: Vec3) -> Vec3 {
        box_reach(self.rotation, size * 0.5)
    }

    pub fn fuzzy_eq(&self, other: &CFrame, epsilon: f32) -> bool {
        self.components()
            .iter()
            .zip(other.components())
            .all(|(a, b)| (a - b).abs() <= epsilon)
    }
}

fn largest_diagonal(m: &[[f32; 3]; 3]) -> (usize, usize, usize) {
    let i = if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        0
    } else if m[1][1] > m[2][2] {
        1
    } else {
        2
    };
    (i, (i + 1) % 3, (i + 2) % 3)
}

pub fn unit_turn(q: Quat) -> Quat {
    let squared = (q.x * q.x + q.y * q.y) + (q.z * q.z + q.w * q.w);
    let over = 1.0 / flushed(squared).sqrt();
    Quat::from_xyzw(q.x * over, q.y * over, q.z * over, q.w * over)
}

fn rotation_vector(rotation: Mat3) -> Vec3 {
    let (axis, angle) = axis_angle(rotation);
    axis * angle
}

fn axis_angle(rotation: Mat3) -> (Vec3, f32) {
    if rotation.is_nan() {
        return (Vec3::NAN, f32::NAN);
    }
    let m = rotation.transpose().to_cols_array_2d();
    let cosine = (0.5 * (m[0][0] + m[1][1] + m[2][2] - 1.0)).clamp(-1.0, 1.0);
    let angle = f64::from(cosine).acos() as f32;
    if angle <= 0.0 {
        return (Vec3::ZERO, 0.0);
    }
    if angle < std::f32::consts::PI {
        let axis = Vec3::new(m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]);
        let length = (axis.x * axis.x + axis.y * axis.y + axis.z * axis.z).sqrt();
        if length == 0.0 {
            return (Vec3::ZERO, angle);
        }
        return (axis * (1.0 / length), angle);
    }
    let (i, j, k) = largest_diagonal(&m);
    let mut axis = [0.0; 3];
    axis[i] = 0.5 * (m[i][i] - m[j][j] - m[k][k] + 1.0).sqrt();
    let over = 0.5 / axis[i];
    axis[j] = over * m[i.min(j)][i.max(j)];
    axis[k] = over * m[i.min(k)][i.max(k)];
    (Vec3::from_array(axis), angle)
}

fn turned_by(vector: Vec3) -> Mat3 {
    if vector == Vec3::ZERO {
        return Mat3::IDENTITY;
    }
    let Vec3 { x, y, z } = vector;
    let angle = (x * x + y * y + z * z).sqrt();
    let Vec3 { x, y, z } = vector * (1.0 / angle);
    let (sine, cosine) = f64::from(angle).sin_cos();
    let (sine, cosine) = (sine as f32, cosine as f32);
    let rest = 1.0 - cosine;
    let (xy, xz, yz) = (x * y * rest, x * z * rest, y * z * rest);
    Mat3::from_cols(
        Vec3::new(x * x * rest + cosine, xy + z * sine, xz - y * sine),
        Vec3::new(xy - z * sine, y * y * rest + cosine, yz + x * sine),
        Vec3::new(xz + y * sine, yz - x * sine, z * z * rest + cosine),
    )
}

fn fused_turn(rotation: Mat3, v: Vec3) -> Vec3 {
    let step =
        |a: Vec3, b: f32, sum: Vec3| (a.as_dvec3() * f64::from(b) + sum.as_dvec3()).as_vec3();
    step(
        rotation.z_axis,
        v.z,
        step(rotation.y_axis, v.y, rotation.x_axis * v.x),
    )
}

fn fused_place(frame: CFrame, v: Vec3) -> Vec3 {
    frame.position + fused_turn(frame.rotation, v)
}

fn fused_product(a: Mat3, b: Mat3) -> Mat3 {
    Mat3::from_cols(
        fused_turn(a, b.x_axis),
        fused_turn(a, b.y_axis),
        fused_turn(a, b.z_axis),
    )
}

impl Mul for CFrame {
    type Output = CFrame;

    fn mul(self, rhs: CFrame) -> CFrame {
        CFrame {
            position: fused_place(self, rhs.position),
            rotation: fused_product(self.rotation, rhs.rotation),
        }
    }
}

impl Mul<Vector3> for CFrame {
    type Output = Vector3;

    fn mul(self, rhs: Vector3) -> Vector3 {
        self.point_to_world_space(rhs)
    }
}

impl From<rbx_types::CFrame> for CFrame {
    fn from(cf: rbx_types::CFrame) -> Self {
        let p = cf.position;
        let m = cf.orientation; // m.x, m.y, m.z are rows
        Self::from_components([
            p.x, p.y, p.z, m.x.x, m.x.y, m.x.z, m.y.x, m.y.y, m.y.z, m.z.x, m.z.y, m.z.z,
        ])
    }
}

impl From<CFrame> for rbx_types::CFrame {
    fn from(cf: CFrame) -> Self {
        let c = cf.components();
        rbx_types::CFrame::new(
            rbx_types::Vector3::new(c[0], c[1], c[2]),
            rbx_types::Matrix3::new(
                rbx_types::Vector3::new(c[3], c[4], c[5]),
                rbx_types::Vector3::new(c[6], c[7], c[8]),
                rbx_types::Vector3::new(c[9], c[10], c[11]),
            ),
        )
    }
}

/// Half the size of the world-axis-aligned box around a box `half` its
/// size each way along the axes of `rotation` (which may scale them).
pub fn box_reach(rotation: Mat3, half: Vec3) -> Vec3 {
    let r = rotation;
    r.x_axis.abs() * half.x + r.y_axis.abs() * half.y + r.z_axis.abs() * half.z
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    const EPS: f32 = 1e-5;

    #[test]
    fn components_round_trip() {
        let c = [1.0, 2.0, 3.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        assert_eq!(CFrame::from_components(c).components(), c);
    }

    #[test]
    fn right_vector_is_first_column() {
        // Rows: (R00 R01 R02) = (0 -1 0), (R10 R11 R12) = (1 0 0), (R20 R21 R22) = (0 0 1)
        let cf =
            CFrame::from_components([0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(cf.right_vector(), Vector3::new(0.0, 1.0, 0.0));
        assert_eq!(cf.up_vector(), Vector3::new(-1.0, 0.0, 0.0));
        assert_eq!(cf.look_vector(), Vector3::new(0.0, 0.0, -1.0));
    }

    /// Lerping between slightly skewed rotations (as saved in places)
    /// gives an orthonormal one.
    #[test]
    fn lerp_rotation_is_orthonormal() {
        let mut skewed = CFrame::angles(0.0, 0.4, 0.0);
        skewed.rotation *= 1.001;
        let r = skewed.lerp(skewed, 0.5).rotation;
        assert!((r.transpose() * r).abs_diff_eq(Mat3::IDENTITY, EPS));
    }

    #[test]
    fn inverse_cancels() {
        let cf = CFrame::from_position(Vec3::new(5.0, -2.0, 9.0)) * CFrame::angles(0.3, 1.1, -0.7);
        assert!((cf * cf.inverse()).fuzzy_eq(&CFrame::IDENTITY, EPS));
        assert!((cf.inverse() * cf).fuzzy_eq(&CFrame::IDENTITY, EPS));
    }

    #[test]
    fn euler_round_trip() {
        let (rx, ry, rz) = (0.4, -0.9, 1.3);
        let (a, b, c) = CFrame::angles(rx, ry, rz).to_euler_angles_xyz();
        assert!((a - rx).abs() < EPS && (b - ry).abs() < EPS && (c - rz).abs() < EPS);
    }

    #[test]
    fn angles_y_rotates_look_toward_minus_x() {
        // Rotating 90 degrees about +Y turns the default look (-Z) to -X.
        let look = CFrame::angles(0.0, FRAC_PI_2, 0.0).look_vector();
        assert!(look.fuzzy_eq(Vector3::new(-1.0, 0.0, 0.0), EPS));
    }

    #[test]
    fn look_at_points_at_target() {
        let cf = CFrame::look_at(Vec3::ZERO, Vec3::new(0.0, 0.0, -10.0), Vec3::Y);
        assert!(cf.fuzzy_eq(&CFrame::IDENTITY, EPS));
        let cf = CFrame::look_at(Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.0, 2.0, 3.0), Vec3::Y);
        assert!(cf.look_vector().fuzzy_eq(Vector3::X_AXIS, EPS));
    }

    /// Studio 0.747's components for looks along `up`.
    #[test]
    fn look_at_along_up_falls_back() {
        let at = |at: Vec3, target: Vec3, up: Vec3| CFrame::look_at(at, target, up).components();
        let down = at(Vec3::new(0.0, 10.0, 0.0), Vec3::ZERO, Vec3::Y);
        assert_eq!(down, [0., 10., 0., 0., 1., 0., 0., 0., 1., 1., 0., 0.]);
        let up = at(Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0), Vec3::Y);
        assert_eq!(up, [0., 0., 0., 0., 1., 0., 0., 0., -1., -1., 0., 0.]);
        let along_x = at(Vec3::ZERO, Vec3::new(5.0, 0.0, 0.0), Vec3::X);
        assert_eq!(along_x, [0., 0., 0., 0., 0., -1., 0., 1., 0., 1., 0., 0.]);
        let along_z = at(Vec3::ZERO, Vec3::new(0.0, 0.0, 5.0), Vec3::Z);
        assert_eq!(along_z, [0., 0., 0., 0., 1., 0., 1., 0., 0., 0., 0., -1.]);
        // Within 5e-7 of vertical it falls back; at 5e-7 it doesn't.
        let right = |off: f32| {
            CFrame::look_at(Vec3::Y, Vec3::new(0.0, 0.0, off), Vec3::Y)
                .rotation
                .x_axis
        };
        assert!((right(4.9e-7) - Vec3::Z).length() < 1e-6);
        assert!((right(5e-7) + Vec3::X).length() < 1e-6);
        // A zero up gives NaN, as Studio's does.
        assert!(at(Vec3::ZERO, Vec3::NEG_Z, Vec3::ZERO)[3].is_nan());
    }

    #[test]
    fn point_space_conversions() {
        let cf =
            CFrame::from_position(Vec3::new(10.0, 0.0, 0.0)) * CFrame::angles(0.0, FRAC_PI_2, 0.0);
        let world = cf * Vector3::new(0.0, 0.0, -1.0);
        assert!(world.fuzzy_eq(Vector3::new(9.0, 0.0, 0.0), EPS));
        assert!(
            cf.point_to_object_space(world)
                .fuzzy_eq(Vector3::new(0.0, 0.0, -1.0), EPS)
        );
    }

    #[test]
    fn object_space_points_round_as_studio_rounds_them() {
        let turned = |height: f32| {
            let half = 0.707_106_77;
            CFrame {
                position: Vec3::new(0.0, height, 0.0),
                rotation: Mat3::from_cols(
                    Vec3::new(half, 0.0, -half),
                    Vec3::Y,
                    Vec3::new(half, 0.0, half),
                ),
            }
        };
        for (along, local) in [
            (7.071_068, [10.0, 0.5, 8.684_901e-8]),
            (2.828_427, [3.999_999_8, 0.5, -5.075_220_6e-8]),
            (5.656_854_6, [8.0, 0.5, -2.002_606_2e-7]),
        ] {
            let world = Vector3::new(along, 100.0, -along);
            let found = turned(99.5).point_to_object_space(world);
            assert_eq!(found, Vector3::new(local[0], local[1], local[2]));
        }
    }

    #[test]
    fn rotations_compose_as_studio_rounds_them() {
        let turn = |r: [f32; 9]| {
            let mut c = [0.0; 12];
            c[3..].copy_from_slice(&r);
            CFrame::from_components(c)
        };
        let first = turn([
            0.9362934,
            -0.18979606,
            0.29552022,
            0.2957736,
            0.879838,
            -0.37202555,
            -0.18940094,
            0.43573213,
            0.87992316,
        ]);
        let second = turn([
            0.83838665,
            -0.2593434,
            0.47942555,
            0.542472,
            0.48286504,
            -0.687434,
            -0.05321634,
            0.83641046,
            0.54551405,
        ]);
        let third = turn([
            0.7071055, -0.0, 0.7071081, 0.0, 1.0, -0.0, -0.7071081, 0.0, 0.7071055,
        ]);
        for (found, rows) in [
            (
                first * second,
                [
                    0.66629034,
                    -0.08729118,
                    0.74056566,
                    0.745058,
                    0.036970004,
                    -0.6659743,
                    0.030754976,
                    0.99549663,
                    0.089669704,
                ],
            ),
            (
                second * third.inverse(),
                [
                    0.93183357,
                    -0.2593434,
                    -0.25382555,
                    -0.1025052,
                    0.48286504,
                    -0.86967474,
                    0.3481078,
                    0.83641046,
                    0.42336568,
                ],
            ),
        ] {
            assert_eq!(found.components()[3..], rows);
        }
    }

    #[test]
    fn positions_and_vectors_turn_as_studio_rounds_them() {
        let a = CFrame::from_components([
            14.948343,
            -2.7137113,
            -7.6403112,
            -0.70738095,
            0.36412483,
            0.6058261,
            0.6878055,
            0.15706925,
            0.708698,
            0.1628979,
            0.91801,
            -0.36155486,
        ]);
        let b = CFrame::from_components([
            1.1585306,
            -7.401398,
            -18.219446,
            -0.48468298,
            -0.85859627,
            -0.16701739,
            0.113198996,
            -0.2509106,
            0.96136874,
            -0.867334,
            0.44705284,
            0.21880434,
        ]);
        let v = Vector3(Vec3::from_array([11.937458, 0.59729826, -3.192163]));
        for (found, studio) in [
            (
                a * b,
                [
                    0.39597225,
                    -15.991484,
                    -7.6588173,
                    -0.14137948,
                    0.78682816,
                    0.6007605,
                    -0.93026537,
                    -0.3131321,
                    0.1911922,
                    0.3385528,
                    -0.5318361,
                    0.77622956,
                ],
            ),
            (
                a.inverse(),
                [
                    13.685269,
                    1.9970592,
                    -9.895287,
                    -0.70738095,
                    0.6878055,
                    0.1628979,
                    0.36412483,
                    0.15706925,
                    0.91801,
                    0.6058261,
                    0.708698,
                    -0.36155486,
                ],
            ),
            (
                a.to_object_space(b),
                [
                    4.8071156,
                    -15.469257,
                    -7.851445,
                    0.27942753,
                    0.5076009,
                    0.81502235,
                    -0.9549263,
                    0.058352392,
                    0.29105085,
                    0.10017915,
                    -0.859614,
                    0.5010268,
                ],
            ),
        ] {
            assert_eq!(found.components(), studio);
        }
        for (found, studio) in [
            (a * v, [4.787609, 3.3284745, -3.9932566]),
            (
                a.point_to_object_space(v),
                [5.1317673, 3.5071642, -1.0858169],
            ),
            (
                a.vector_to_world_space(v),
                [-10.160734, 6.042186, 3.6470547],
            ),
            (
                a.vector_to_object_space(v),
                [-8.553502, 1.5101047, 8.809469],
            ),
        ] {
            assert_eq!(found.0.to_array(), studio);
        }
    }

    #[test]
    fn a_rotation_that_cannot_be_cleaned_has_unsigned_nans() {
        for rows in [[0.0; 9], [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]] {
            let mut c = [0.0; 12];
            c[3..].copy_from_slice(&rows);
            let cleaned = CFrame::from_components(c).orthonormalize().components();
            assert!(cleaned[3..].iter().any(|v| v.is_nan()));
            assert!(
                cleaned[3..]
                    .iter()
                    .all(|v| !v.is_nan() || v.is_sign_positive())
            );
        }
    }

    #[test]
    fn rbx_types_round_trip_preserves_rows() {
        let cf = CFrame::from_position(Vec3::new(1.0, 2.0, 3.0)) * CFrame::angles(0.2, 0.5, 0.9);
        let rbx: rbx_types::CFrame = cf.into();
        let c = cf.components();
        assert_eq!(rbx.orientation.x.y, c[4]); // R01
        assert_eq!(rbx.orientation.y.x, c[6]); // R10
        assert_eq!(CFrame::from(rbx), cf);
    }
}
