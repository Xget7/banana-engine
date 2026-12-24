use glam::{Mat3, Mat4, Vec4};

use super::*;
use crate::{Aabb, Frustum};

pub(crate) const SLOTS: usize = 32;
pub(crate) const FACES: usize = 6;
pub(crate) const MAP_SIZE: u32 = 256;
const NEAR: f32 = 0.1;
const FADE_SECONDS: f32 = 0.25;
const KEPT_NEARER: f32 = 0.9;
const FACE_HALF_DIAGONAL: f32 = 0.956;
const AXES: [(Vec3, Vec3, Vec3); FACES] = [
    (Vec3::X, Vec3::Z, Vec3::Y),
    (Vec3::NEG_X, Vec3::NEG_Z, Vec3::Y),
    (Vec3::Y, Vec3::X, Vec3::Z),
    (Vec3::NEG_Y, Vec3::NEG_X, Vec3::Z),
    (Vec3::Z, Vec3::NEG_X, Vec3::Y),
    (Vec3::NEG_Z, Vec3::X, Vec3::Y),
];

#[derive(Debug)]
pub(super) struct Atlas {
    pub(super) view: wgpu::TextureView,
    pub(super) layers: Vec<wgpu::TextureView>,
}

impl Atlas {
    pub(super) fn new(device: &wgpu::Device, size: u32, layers: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rook lamp maps"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let layers = (0..layers)
            .map(|layer| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        Self { view, layers }
    }
}

#[derive(Debug, Clone, Copy)]
struct Slot {
    light: usize,
    weight: f32,
    dirty: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Caster {
    shape: DrawShape,
    position: Vec3,
    rotation: Mat3,
    size: Vec3,
}

impl Caster {
    fn of(part: &PartInstance) -> Option<Self> {
        (part.space == Space::Workspace
            && part.cast_shadow
            && part.transparency <= 0.0
            && !part.over
            && matches!(part.layer, Layer::Base))
        .then_some(Self {
            shape: part.shape,
            position: part.position,
            rotation: part.rotation,
            size: part.size,
        })
    }

    fn bounds(&self) -> Aabb {
        let half = self.size.abs() * 0.5;
        let extent = self.rotation.x_axis.abs() * half.x
            + self.rotation.y_axis.abs() * half.y
            + self.rotation.z_axis.abs() * half.z;
        Aabb {
            min: self.position - extent,
            max: self.position + extent,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Face {
    pub(crate) layer: usize,
    pub(crate) view_proj: Mat4,
}

#[derive(Debug, Default)]
pub(crate) struct LampMaps {
    slots: [Option<Slot>; SLOTS],
    casters: Vec<Option<Caster>>,
    all_known: bool,
    last: Option<crate::Instant>,
}

fn view_proj(light: &GpuLight, face: usize) -> Mat4 {
    let (forward, right, up) = AXES[face];
    let at = light.at();
    let far = light.radius().max(2.0 * NEAR);
    let k = NEAR / (far - NEAR);
    let row = |axis: Vec3| axis.extend(-axis.dot(at));
    Mat4::from_cols(
        row(right),
        row(up),
        Vec4::new(0.0, 0.0, 0.0, k * far) - row(forward) * k,
        row(forward),
    )
    .transpose()
}

fn lit_faces(light: &GpuLight) -> u8 {
    let kind = light.kind[0];
    if kind < 0.5 {
        return (1 << FACES) - 1;
    }
    let open = if kind > 1.5 {
        light.face_v[3].clamp(-1.0, 1.0).acos()
    } else {
        light.direction[3].atan()
    };
    let towards = Vec3::from_slice(&light.direction[..3]);
    let least = (open + FACE_HALF_DIAGONAL).min(std::f32::consts::PI).cos();
    (0..FACES)
        .filter(|&face| AXES[face].0.dot(towards) >= least)
        .fold(0, |mask, face| mask | 1 << face)
}

fn faces_seeing(light: &GpuLight, caster: &Caster) -> u8 {
    let bounds = caster.bounds();
    let nearest = light.at().clamp(bounds.min, bounds.max);
    if nearest.distance(light.at()) > light.radius() {
        return 0;
    }
    (0..FACES)
        .filter(|&face| Frustum::of(view_proj(light, face)).sees(bounds, 0.0))
        .fold(0, |mask, face| mask | 1 << face)
}

impl LampMaps {
    pub(super) fn used(&self) -> bool {
        self.slots.iter().any(Option::is_some)
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn forget_casters(&mut self) {
        self.casters.clear();
        self.all_known = false;
    }

    pub(super) fn redraw_all(&mut self) {
        for slot in self.slots.iter_mut().flatten() {
            slot.dirty = u8::MAX;
        }
    }

    pub(super) fn redraw_light(&mut self, light: usize) {
        for slot in self.slots.iter_mut().flatten() {
            if slot.light == light {
                slot.dirty = u8::MAX;
            }
        }
    }

    pub(super) fn casters_changed(
        &mut self,
        lights: &[GpuLight],
        scene: &Scene,
        changed: &[usize],
    ) {
        if !self.all_known {
            self.casters = scene.parts.iter().map(Caster::of).collect();
            self.all_known = true;
            self.redraw_all();
            return;
        }
        if self.casters.len() < scene.parts.len() {
            self.casters.resize(scene.parts.len(), None);
        }
        for &i in changed.iter().filter(|&&i| i < scene.parts.len()) {
            let new = Caster::of(&scene.parts[i]);
            let old = std::mem::replace(&mut self.casters[i], new);
            if old == new {
                continue;
            }
            for slot in self.slots.iter_mut().flatten() {
                let Some(light) = lights.get(slot.light) else {
                    continue;
                };
                for caster in [old, new].iter().flatten() {
                    slot.dirty |= faces_seeing(light, caster);
                }
            }
        }
    }

    pub(super) fn assign(&mut self, lights: &mut [GpuLight], eye: Vec3, on: bool) -> Vec<usize> {
        let now = crate::Instant::now();
        let fresh = !self.used() && self.last.is_none();
        let step = self.last.map_or(0.0, |last| {
            (now - last).as_secs_f32().min(0.1) / FADE_SECONDS
        });
        self.last = on.then_some(now);
        let mut wanted: Vec<(f32, usize)> = lights
            .iter()
            .enumerate()
            .filter(|(_, light)| on && light.shadows())
            .map(|(i, light)| {
                let held = self.slots.iter().flatten().any(|slot| slot.light == i);
                let kept = if held { KEPT_NEARER } else { 1.0 };
                (eye.distance(light.at()) * kept, i)
            })
            .collect();
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        wanted.truncate(SLOTS);
        let mut changed = Vec::new();
        for slot in &mut self.slots {
            let Some(held) = slot else {
                continue;
            };
            let light = held.light;
            let alive = on && lights.get(light).is_some_and(GpuLight::shadows);
            let before = held.weight;
            held.weight = if wanted.iter().any(|w| w.1 == light) {
                (held.weight + step).min(1.0)
            } else if alive {
                held.weight - step
            } else {
                0.0
            };
            if held.weight <= 0.0 {
                *slot = None;
                changed.push(light);
            } else if held.weight != before {
                changed.push(light);
            }
        }
        for &(_, light) in &wanted {
            if self.slots.iter().flatten().any(|slot| slot.light == light) {
                continue;
            }
            let Some(free) = self.slots.iter_mut().find(|slot| slot.is_none()) else {
                break;
            };
            *free = Some(Slot {
                light,
                weight: if fresh { 1.0 } else { step.clamp(0.01, 1.0) },
                dirty: u8::MAX,
            });
            changed.push(light);
        }
        for (i, light) in lights.iter_mut().enumerate() {
            let held = self
                .slots
                .iter()
                .enumerate()
                .find_map(|(n, slot)| slot.filter(|s| s.light == i).map(|s| (n, s.weight)));
            let (slot, weight) = held.unwrap_or((0, 0.0));
            light.part_min[3] = weight;
            light.part_max[3] = slot as f32;
        }
        changed.retain(|&i| i < lights.len());
        changed
    }

    pub(super) fn take_faces(&mut self, lights: &[GpuLight]) -> Vec<Face> {
        let mut faces = Vec::new();
        for (n, slot) in self.slots.iter_mut().enumerate() {
            let Some(slot) = slot else {
                continue;
            };
            let Some(light) = lights.get(slot.light) else {
                continue;
            };
            let dirty = std::mem::take(&mut slot.dirty) & lit_faces(light);
            faces.extend(
                (0..FACES)
                    .filter(|face| dirty & 1 << face != 0)
                    .map(|face| Face {
                        layer: n * FACES + face,
                        view_proj: view_proj(light, face),
                    }),
            );
        }
        faces
    }
}
