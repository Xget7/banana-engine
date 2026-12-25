use glam::{Vec2, Vec3};

const EPSILON: f32 = 1e-4;

#[derive(Clone, Copy)]
pub(super) struct Ray {
    pub(super) origin: Vec3,
    pub(super) dir: Vec3,
}

impl Ray {
    fn at(self, t: f32) -> Vec3 {
        self.origin + self.dir * t
    }

    fn meets_plane(self, normal: Vec3, offset: f32) -> Option<Vec3> {
        let closing = self.dir.dot(normal);
        if closing.abs() < EPSILON {
            return None;
        }
        let t = (offset - self.origin.dot(normal)) / closing;
        (t >= 0.0).then(|| self.at(t))
    }
}

fn roots(a: f32, b: f32, c: f32) -> impl Iterator<Item = f32> {
    let under = b * b - 4.0 * a * c;
    let found = (a.abs() > EPSILON && under >= 0.0).then(|| {
        let root = under.sqrt();
        [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)]
    });
    found.into_iter().flatten().filter(|&t| t >= 0.0)
}

pub(super) fn cuboid(ray: Ray, size: Vec3) -> bool {
    let half = size.abs() * 0.5;
    (0..3).any(|axis| {
        [-half[axis], half[axis]].into_iter().any(|side| {
            ray.meets_plane(Vec3::AXES[axis], side).is_some_and(|p| {
                (0..3).all(|other| other == axis || p[other].abs() <= half[other] + EPSILON)
            })
        })
    })
}

pub(super) fn ball(ray: Ray, radius: f32) -> bool {
    let along = ray.dir.dot(ray.origin);
    roots(
        1.0,
        2.0 * along,
        ray.origin.length_squared() - radius * radius,
    )
    .next()
    .is_some()
}

pub(super) fn half_ball(ray: Ray, radius: f32) -> bool {
    let along = ray.dir.dot(ray.origin);
    let round = roots(
        1.0,
        2.0 * along,
        ray.origin.length_squared() - radius * radius,
    )
    .any(|t| ray.at(t).x <= EPSILON);
    let flat = ray
        .meets_plane(Vec3::X, 0.0)
        .is_some_and(|p| p.length() <= radius);
    radius > 0.0 && (round || flat)
}

pub(super) struct Tube {
    pub(super) radius: f32,
    pub(super) inner: f32,
    pub(super) height: f32,
    pub(super) angle: f32,
}

impl Tube {
    fn holds(&self, p: Vec3) -> bool {
        let rho = p.truncate().length();
        let turn = p.y.atan2(p.x).to_degrees().rem_euclid(360.0);
        rho <= self.radius + EPSILON
            && rho >= self.inner - EPSILON
            && p.z.abs() <= self.height.abs() * 0.5 + EPSILON
            && (self.angle >= 360.0 || turn <= self.angle + 0.01)
    }

    pub(super) fn meets(&self, ray: Ray) -> bool {
        let half = self.height.abs() * 0.5;
        let caps = [-half, half]
            .into_iter()
            .filter_map(|z| ray.meets_plane(Vec3::Z, z));
        let (o, d) = (ray.origin.truncate(), ray.dir.truncate());
        let walls = [self.radius, self.inner].into_iter().flat_map(|r| {
            roots(
                d.length_squared(),
                2.0 * o.dot(d),
                o.length_squared() - r * r,
            )
            .map(|t| ray.at(t))
        });
        let cuts = [0.0, self.angle]
            .into_iter()
            .filter(|_| self.angle < 360.0)
            .filter_map(|degrees| {
                let (sin, cos) = degrees.to_radians().sin_cos();
                ray.meets_plane(Vec3::new(-sin, cos, 0.0), 0.0)
            });
        self.angle > 0.0 && caps.chain(walls).chain(cuts).any(|p| self.holds(p))
    }
}

pub(super) fn cone(ray: Ray, radius: f32, height: f32) -> bool {
    if radius <= 0.0 || height <= 0.0 {
        return false;
    }
    let base = ray
        .meets_plane(Vec3::Z, 0.0)
        .is_some_and(|p| p.truncate().length() <= radius);
    let slope = radius / height;
    let (o, d) = (ray.origin.truncate(), ray.dir.truncate());
    let (z, dz) = ((ray.origin.z + height) * slope, ray.dir.z * slope);
    let side = roots(
        d.length_squared() - dz * dz,
        2.0 * (o.dot(d) - z * dz),
        o.length_squared() - z * z,
    )
    .any(|t| {
        let at = ray.at(t).z;
        (-height..=0.0).contains(&at)
    });
    base || side
}

pub(super) fn front_of_quad(ray: Ray, size: Vec2) -> bool {
    ray.dir.z > 0.0
        && ray
            .meets_plane(Vec3::Z, 0.0)
            .is_some_and(|p| p.x.abs() <= size.x.abs() * 0.5 && p.y.abs() <= size.y.abs() * 0.5)
}

pub(super) fn segment_distance(at: Vec2, from: Vec2, to: Vec2) -> f32 {
    let along = to - from;
    let part = ((at - from).dot(along) / along.length_squared().max(EPSILON)).clamp(0.0, 1.0);
    at.distance(from + along * part)
}

#[cfg(test)]
mod tests;
