use std::f32::consts::TAU;

use glam::Vec2;
use rook_dom::{Dom, InstanceId};
use rook_types::{ColorSequence, GuiQuad, ImagePaint, NumberSequence, Paint};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::images::{Images, property_source};
use crate::layout::{Layout, Placed, turn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitterCall {
    Emit(u32),
    Clear,
}

const MOST_BURST: u32 = 10_000;

#[derive(Debug, Clone)]
struct Particle {
    position: Vec2,
    velocity: Vec2,
    age: f32,
    lifetime: f32,
    rotation: f32,
    spin: f32,
    seed: u32,
}

impl Particle {
    fn life(&self) -> f32 {
        if self.lifetime > 0.0 {
            (self.age / self.lifetime).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    fn step(&mut self, dt: f32, acceleration: Vec2, damping: f32) {
        self.age += dt;
        self.position += self.velocity * dt + acceleration * (0.5 * dt * dt);
        self.velocity = (self.velocity + acceleration * dt) * damping;
        self.rotation += self.spin * dt;
    }
}

#[derive(Debug, Default)]
struct Pool {
    particles: Vec<Particle>,
    rng: Rng,
    anchor: Option<(Vec2, f32)>,
    parent: Option<InstanceId>,
}

impl Pool {
    fn new(id: InstanceId) -> Self {
        Self {
            rng: Rng::new(id.to_ref().0),
            ..Self::default()
        }
    }

    fn birth(&mut self, dom: &Dom, id: InstanceId, parent: Placed) {
        let lifetime = range(dom, id, "Lifetime").unwrap_or([1.0, 2.0]);
        let life = self.rng.between(lifetime);
        if life <= 0.0 {
            return;
        }
        let size = parent.size();
        let offset = vector2(dom, id, "EmissionOffset");
        let spread = vector2(dom, id, "EmissionSpread");
        let center = parent.center() + turn(parent.rotation, offset * size);
        let bounding = dom.enum_item_property(id, "EmissionMode") == Some("BoundingBox");
        let half = if bounding {
            size * 0.5 + spread * size
        } else {
            spread * size
        };
        let local = if bounding {
            Vec2::new(self.rng.signed(), self.rng.signed()) * half
        } else {
            let angle = self.rng.next() * TAU;
            Vec2::new(angle.cos(), angle.sin()) * half * self.rng.next().sqrt()
        };
        let position = center + turn(parent.rotation, local);
        let angle = dom.float_property(id, "EmissionAngle").unwrap_or(0.0)
            + dom.float_property(id, "SpreadAngle").unwrap_or(0.0) * self.rng.signed();
        let direction = turn(parent.rotation + angle, Vec2::NEG_Y);
        let speed = self
            .rng
            .between(range(dom, id, "Speed").unwrap_or([0.0, 0.0]));
        let rotation = self
            .rng
            .between(range(dom, id, "Rotation").unwrap_or([0.0, 0.0]));
        let spin = self
            .rng
            .between(range(dom, id, "RotSpeed").unwrap_or([0.0, 0.0]));
        let seed = (self.rng.next() * 16_777_216.0) as u32;
        self.particles.push(Particle {
            position,
            velocity: direction * speed,
            age: 0.0,
            lifetime: life,
            rotation,
            spin,
            seed,
        });
    }

    fn follow(&mut self, dom: &Dom, id: InstanceId, parent: Placed) -> bool {
        let now = (parent.center(), parent.rotation);
        let moved = match self.anchor {
            Some((center, turned)) if dom.bool_property(id, "LockedToParent") == Some(true) => {
                let spin = parent.rotation - turned;
                if center != parent.center() || spin != 0.0 {
                    for p in &mut self.particles {
                        p.position = parent.center() + turn(spin, p.position - center);
                        p.rotation += spin;
                    }
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        self.anchor = Some(now);
        moved
    }
}

#[derive(Debug, Default)]
pub(crate) struct Emitters {
    pools: FxHashMap<InstanceId, Pool>,
    pending: Vec<(InstanceId, EmitterCall)>,
    now: f64,
    stepped: Option<f64>,
}

impl Emitters {
    pub(crate) fn note(&mut self, calls: impl IntoIterator<Item = (InstanceId, EmitterCall)>) {
        self.pending.extend(calls);
    }

    pub(crate) fn set_time(&mut self, seconds: f64) {
        self.now = seconds.max(0.0);
    }

    pub(crate) fn step(&mut self, dom: &Dom, layout: &Layout) -> Vec<InstanceId> {
        let dt = match self.stepped {
            Some(last) if self.now > last => ((self.now - last) as f32).min(1.0),
            _ => 0.0,
        };
        self.stepped = Some(self.now);
        let mut changed = FxHashSet::default();
        for (id, call) in std::mem::take(&mut self.pending) {
            if dom.class_name(id) != "ParticleEmitter2D" {
                continue;
            }
            let Some(parent) = dom.parent(id) else {
                continue;
            };
            let parent_placed = layout.placed.get(&parent).copied();
            let pool = self.pools.entry(id).or_insert_with(|| Pool::new(id));
            match call {
                EmitterCall::Emit(n) => {
                    if let Some(parent_placed) = parent_placed {
                        for _ in 0..n.min(MOST_BURST) {
                            pool.birth(dom, id, parent_placed);
                        }
                    }
                }
                EmitterCall::Clear => pool.particles.clear(),
            }
            changed.insert(parent);
        }
        let mut gone = Vec::new();
        for (&id, pool) in &mut self.pools {
            let parent = dom.parent(id);
            if pool.parent != parent {
                if let Some(old) = pool.parent {
                    changed.insert(old);
                }
                pool.parent = parent;
            }
            let Some(parent) = parent else {
                gone.push(id);
                continue;
            };
            if dom.get(id).is_none() || dom.is_destroyed(id) {
                gone.push(id);
                continue;
            }
            let Some(parent_placed) = layout.placed.get(&parent).copied() else {
                continue;
            };
            let followed = pool.follow(dom, id, parent_placed);
            let scale = dom
                .float_property(id, "TimeScale")
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
            let step = dt * scale;
            let lived = !pool.particles.is_empty();
            if step > 0.0 && lived {
                let acceleration = turn(parent_placed.rotation, vector2(dom, id, "Acceleration"));
                let drag = dom.float_property(id, "Drag").unwrap_or(0.0);
                let damping = (-std::f32::consts::LN_2 * drag * step).exp();
                for p in &mut pool.particles {
                    p.step(step, acceleration, damping);
                }
                pool.particles.retain(|p| p.age < p.lifetime);
            }
            if followed || (step > 0.0 && lived) {
                changed.insert(parent);
            }
        }
        for id in gone {
            self.pools.remove(&id);
        }
        changed.into_iter().collect()
    }

    pub(crate) fn emit(
        &self,
        dom: &Dom,
        parent: InstanceId,
        clip: [f32; 4],
        images: &mut Images,
        out: &mut Vec<GuiQuad>,
    ) {
        let mut ids: Vec<InstanceId> = (dom.children(parent).iter())
            .copied()
            .filter(|&id| dom.class_name(id) == "ParticleEmitter2D")
            .collect();
        if ids.is_empty() {
            return;
        }
        ids.sort_by_key(|&id| dom.number_property(id, "ZIndex").unwrap_or(0.0) as i64);
        for id in ids {
            let Some(pool) = self.pools.get(&id) else {
                continue;
            };
            if pool.particles.is_empty() {
                continue;
            }
            let source = property_source(dom, id, "TextureContent");
            let texture = match &source {
                Some(source) => images.get_source(dom, source, Some(parent)),
                None => None,
            };
            if source.is_some() && texture.is_none() {
                continue;
            }
            let size = dom.number_sequence_property(id, "Size");
            let transparency = dom.number_sequence_property(id, "Transparency");
            let squash = dom.number_sequence_property(id, "Squash");
            let color = dom.color_sequence_property(id, "Color");
            let brightness = dom.float_property(id, "Brightness").unwrap_or(1.0).max(0.0);
            for p in &pool.particles {
                let t = p.life();
                let full = size.as_ref().map_or(1.0, |s| number_at(s, t, p.seed)) * 2.0;
                let factor = squash
                    .as_ref()
                    .map_or(1.0, |s| number_at(s, t, p.seed).exp2());
                let (width, height) = (full / factor, full * factor);
                if width <= 0.0 || height <= 0.0 {
                    continue;
                }
                let alpha = 1.0
                    - transparency
                        .as_ref()
                        .map_or(0.0, |s| number_at(s, t, p.seed.wrapping_add(64)));
                if alpha <= 0.0 {
                    continue;
                }
                let rgb = color.as_ref().map_or([1.0; 3], |c| color_at(c, t));
                let rgb = rgb.map(|c| c * brightness);
                let paint = match texture {
                    Some(image) => Paint::Image(ImagePaint {
                        hash: image.hash,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        pixelated: false,
                        tiled: false,
                    }),
                    None => Paint::Solid,
                };
                out.push(GuiQuad {
                    center: p.position,
                    size: Vec2::new(width, height),
                    rotation: p.rotation.to_radians(),
                    color: [rgb[0], rgb[1], rgb[2], alpha.clamp(0.0, 1.0)],
                    clip,
                    paint,
                    shape: None,
                    gradient: None,
                });
            }
        }
    }
}

fn range(dom: &Dom, id: InstanceId, name: &str) -> Option<[f32; 2]> {
    dom.number_range_property(id, name).map(|r| [r.min, r.max])
}

fn vector2(dom: &Dom, id: InstanceId, name: &str) -> Vec2 {
    dom.vector2_property(id, name).map_or(Vec2::ZERO, |v| v.0)
}

fn number_at(sequence: &NumberSequence, t: f32, seed: u32) -> f32 {
    let points = &sequence.keypoints;
    let Some(first) = points.first() else {
        return 0.0;
    };
    let at = |i: usize| points[i].value + points[i].envelope * pick(seed, i);
    if t <= first.time {
        return at(0);
    }
    for (i, pair) in points.windows(2).enumerate() {
        let (a, b) = (pair[0].time, pair[1].time);
        if t <= b {
            let s = if b > a { (t - a) / (b - a) } else { 1.0 };
            return at(i) + (at(i + 1) - at(i)) * s;
        }
    }
    at(points.len() - 1)
}

fn color_at(sequence: &ColorSequence, t: f32) -> [f32; 3] {
    let points = &sequence.keypoints;
    let Some(first) = points.first() else {
        return [1.0; 3];
    };
    let rgb = |i: usize| {
        let c = points[i].color;
        [c.r, c.g, c.b]
    };
    if t <= first.time {
        return rgb(0);
    }
    for (i, pair) in points.windows(2).enumerate() {
        let (a, b) = (pair[0].time, pair[1].time);
        if t <= b {
            let s = if b > a { (t - a) / (b - a) } else { 1.0 };
            let (from, to) = (rgb(i), rgb(i + 1));
            return [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * s);
        }
    }
    rgb(points.len() - 1)
}

fn pick(seed: u32, k: usize) -> f32 {
    let h = hash(seed.wrapping_add((k as u32).wrapping_mul(0x85EB_CA6B)));
    (h >> 8) as f32 / (1u32 << 23) as f32 - 1.0
}

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^ (x >> 16)
}

#[derive(Debug, Clone, Default)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x2545_F491_4F6C_DD1D)
    }

    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 24) as f32
    }

    fn between(&mut self, [a, b]: [f32; 2]) -> f32 {
        a + (b - a) * self.next()
    }

    fn signed(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
}
