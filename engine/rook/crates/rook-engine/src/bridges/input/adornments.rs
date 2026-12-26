use glam::{Mat3, Vec2, Vec3};
use rook_dom::{Dom, InstanceId};
use rook_reflection::ClassId;
use rook_types::{Axes, CFrame, Faces, NormalId};

use crate::DataModel;

mod hit;
use hit::Ray;

const LINE_HALF_PIXELS: f32 = 0.5;
const WIRE_PIXELS: f32 = 0.5;
const GRIP_PER_STUD: f32 = 0.01;
const GRIP_REACH: f32 = 2.45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Grip {
    adornment: InstanceId,
    part: Option<usize>,
}

#[derive(Debug, Default)]
pub(crate) struct AdornmentInput {
    hovered: Vec<Grip>,
    held: Vec<(Grip, f32)>,
}

impl AdornmentInput {
    pub(super) fn forget(&mut self, id: InstanceId) {
        self.hovered.retain(|g| g.adornment != id);
        self.held.retain(|(g, _)| g.adornment != id);
    }
}

fn classes() -> [ClassId; 2] {
    static IDS: std::sync::LazyLock<[ClassId; 2]> = std::sync::LazyLock::new(|| {
        let db = rook_reflection::database();
        ["HandleAdornment", "HandlesBase"].map(|name| db.class_by_name(name).expect(name).id)
    });
    *IDS
}

struct View {
    ray: Ray,
    lens: rook_lua_characters::Lens,
    cursor: Vec2,
}

impl View {
    fn screen(&self, point: Vec3) -> Option<Vec2> {
        let local = self.lens.cframe.rotation.transpose() * (point - self.lens.cframe.position);
        let tan = (self.lens.fov.to_radians() * 0.5).tan();
        let size = self.lens.viewport;
        (local.z < 0.0).then(|| {
            let x = local.x / (-local.z * tan * size.x / size.y);
            let y = local.y / (-local.z * tan);
            Vec2::new((x + 1.0) * 0.5 * size.x, (1.0 - y) * 0.5 * size.y)
        })
    }

    fn near_segment(&self, from: Vec3, to: Vec3, pixels: f32) -> bool {
        match (self.screen(from), self.screen(to)) {
            (Some(a), Some(b)) => hit::segment_distance(self.cursor, a, b) < pixels,
            _ => false,
        }
    }

    fn local(&self, position: Vec3, turn: Mat3) -> Ray {
        let back = turn.transpose();
        Ray {
            origin: back * (self.ray.origin - position),
            dir: back * self.ray.dir,
        }
    }

    fn grip_scale(&self, anchor: Vec3) -> f32 {
        self.lens.cframe.position.distance(anchor) * GRIP_PER_STUD
    }
}

struct Adorned {
    position: Vec3,
    turn: Mat3,
    size: Vec3,
}

fn adorned(dom: &Dom, id: InstanceId, pivot: impl Fn(InstanceId) -> CFrame) -> Option<Adorned> {
    let adornee = dom.ref_property(id, "Adornee")?;
    if dom.is_destroyed(adornee)
        || !dom
            .ancestors(adornee)
            .any(|a| dom.class_name(a) == "Workspace")
    {
        return None;
    }
    let (cf, size) = if dom.is_a(adornee, "BasePart") {
        (
            dom.drawn_cframe(adornee)?,
            dom.vector3_property(adornee, "Size")?,
        )
    } else if dom.is_a(adornee, "PVInstance") {
        (pivot(adornee), Vec3::ZERO)
    } else {
        return None;
    };
    Some(Adorned {
        position: cf.position,
        turn: cf.rotation,
        size,
    })
}

fn listens(dom: &Dom, id: InstanceId) -> bool {
    !dom.is_destroyed(id)
        && dom.bool_property(id, "Visible") != Some(false)
        && dom.ancestors(id).any(|a| dom.class_name(a) == "PlayerGui")
}

fn placed(dom: &Dom, id: InstanceId) -> Vec<usize> {
    let mut path: Vec<usize> = std::iter::successors(Some(id), |&at| dom.parent(at))
        .filter_map(|at| dom.children(dom.parent(at)?).iter().position(|&c| c == at))
        .collect();
    path.reverse();
    path
}

fn handle_adornment(
    dom: &Dom,
    wires: &[[Vec3; 2]],
    id: InstanceId,
    on: &Adorned,
    view: &View,
) -> bool {
    let float = |name, default| dom.float_property(id, name).unwrap_or(default);
    let cf: CFrame = dom.cframe_property(id, "CFrame").unwrap_or_default();
    let shift = dom
        .vector3_property(id, "SizeRelativeOffset")
        .unwrap_or(Vec3::ZERO)
        * on.size
        * 0.5;
    let position = on.position + on.turn * (shift + cf.position);
    let turn = on.turn * cf.rotation;
    let ray = view.local(position, turn);
    let (radius, height) = (float("Radius", 1.0), float("Height", 1.0));
    match dom.class_name(id) {
        "BoxHandleAdornment" => {
            hit::cuboid(ray, dom.vector3_property(id, "Size").unwrap_or(Vec3::ONE))
        }
        "SphereHandleAdornment" => hit::ball(ray, radius),
        "PyramidHandleAdornment" => hit::half_ball(ray, float("Size", 1.0) * 0.5),
        "CylinderHandleAdornment" => hit::Tube {
            radius,
            inner: float("InnerRadius", 0.0).clamp(0.0, radius.max(0.0)),
            height,
            angle: float("Angle", 360.0),
        }
        .meets(ray),
        "ConeHandleAdornment" => hit::cone(ray, radius, height),
        "LineHandleAdornment" => {
            let end = position + turn * Vec3::new(0.0, 0.0, -float("Length", 5.0));
            view.near_segment(position, end, float("Thickness", 1.0) * LINE_HALF_PIXELS)
        }
        "WireframeHandleAdornment" => {
            let scale = dom.vector3_property(id, "Scale").unwrap_or(Vec3::ONE);
            wires.iter().any(|&[from, to]| {
                let placed = |v: Vec3| position + turn * (v * scale);
                view.near_segment(placed(from), placed(to), WIRE_PIXELS)
            })
        }
        "ImageHandleAdornment" => hit::front_of_quad(
            ray,
            dom.vector2_property(id, "Size").map_or(Vec2::ONE, |v| v.0),
        ),
        _ => false,
    }
}

fn handles(dom: &Dom, id: InstanceId, on: &Adorned, view: &View) -> Option<usize> {
    let faces = dom.faces_property(id, "Faces").map_or(0x3f, Faces::bits);
    let movement = dom.enum_item_property(id, "Style") == Some("Movement");
    NormalId::ALL
        .into_iter()
        .enumerate()
        .filter(|(_, face)| faces & (1 << face.index()) != 0)
        .filter_map(|(index, face)| {
            let normal = face.normal();
            let out = normal * (on.size.abs() * 0.5).dot(normal.abs());
            let base = on.position + on.turn * out;
            let axis = on.turn * normal;
            let (center, met) = if movement {
                let scale = view.grip_scale(base);
                let (from, to) = (base + axis * 0.67 * scale, base + axis * 19.0 * scale);
                let along = Mat3::from_quat(glam::Quat::from_rotation_arc(Vec3::Z, axis));
                let center = (from + to) * 0.5;
                let tube = hit::Tube {
                    radius: 1.05 * scale,
                    inner: 0.0,
                    height: from.distance(to),
                    angle: 360.0,
                };
                (center, tube.meets(view.local(center, along)))
            } else {
                let center = base + axis * 2.0;
                let radius = GRIP_REACH * view.grip_scale(center);
                (
                    center,
                    hit::ball(view.local(center, Mat3::IDENTITY), radius),
                )
            };
            met.then(|| (index, center.distance_squared(view.ray.origin)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

fn arc_handles(dom: &Dom, id: InstanceId, on: &Adorned, view: &View) -> Option<usize> {
    let axes = dom.axes_property(id, "Axes").map_or(0b111, Axes::bits);
    let radius = on.size.length() * 0.5 + 2.0;
    (0..3).filter(|axis| axes & (1 << axis) != 0).find(|&axis| {
        [-radius, radius].into_iter().any(|along| {
            let center = on.position + on.turn * Vec3::AXES[(axis + 2) % 3] * along;
            let ball = GRIP_REACH * view.grip_scale(center);
            hit::ball(view.local(center, Mat3::IDENTITY), ball)
        })
    })
}

impl DataModel {
    fn adornment_view(&self) -> Option<View> {
        let camera = self.current_camera()?;
        let cursor = self.runtime.world().input.mouse;
        let (origin, dir, _) = self.window_ray(cursor)?;
        let (width, height) = self.input.viewport;
        let lens = rook_lua_characters::Lens {
            viewport: Vec2::new(width as f32, height as f32),
            ..rook_lua_characters::Lens::of(&self.runtime.world().dom, camera)
        };
        Some(View {
            ray: Ray { origin, dir },
            lens,
            cursor: Vec2::new(cursor.0, cursor.1),
        })
    }

    fn adornments_under_cursor(&self) -> Vec<Grip> {
        let ids: Vec<InstanceId> = {
            let mut w = self.runtime.world_mut();
            classes()
                .into_iter()
                .flat_map(|class| {
                    w.dom.track_class(class);
                    w.dom.instances_of(class).unwrap_or_default()
                })
                .collect()
        };
        if ids.is_empty() {
            return Vec::new();
        }
        let Some(view) = self.adornment_view() else {
            return Vec::new();
        };
        let w = self.runtime.world();
        let dom = &w.dom;
        let mut out: Vec<Grip> = ids
            .into_iter()
            .filter(|&id| listens(dom, id))
            .filter_map(|id| {
                let on = adorned(dom, id, |a| rook_lua::pivot_of(&w, a))?;
                let part = match dom.class_name(id) {
                    "Handles" => Some(handles(dom, id, &on, &view)?),
                    "ArcHandles" => Some(arc_handles(dom, id, &on, &view)?),
                    _ => {
                        let wires = w.wire_lines.get(&id).map_or(&[][..], Vec::as_slice);
                        handle_adornment(dom, wires, id, &on, &view).then_some(())?;
                        None
                    }
                };
                Some(Grip {
                    adornment: id,
                    part,
                })
            })
            .collect();
        out.sort_by_cached_key(|g| std::cmp::Reverse(placed(dom, g.adornment)));
        out
    }

    fn fire_grip(&self, grip: Grip, event: &'static str) {
        if self.runtime.world().dom.is_destroyed(grip.adornment) {
            return;
        }
        if grip.part.is_none() {
            self.fire(grip.adornment, event, ());
        } else if let Some(item) = self.grip_item(grip) {
            self.fire(grip.adornment, event, item);
        }
    }

    fn grip_item(&self, grip: Grip) -> Option<mlua::Value> {
        let part = grip.part?;
        let arc = self.runtime.world().dom.class_name(grip.adornment) == "ArcHandles";
        let (name, value) = if arc {
            ("Axis", part as u32)
        } else {
            ("NormalId", NormalId::ALL[part].index() as u32)
        };
        self.runtime.push_enum_item(name, value).ok()
    }

    fn drag_distance(&self, grip: Grip) -> Option<f32> {
        let face = NormalId::ALL[grip.part?];
        let view = self.adornment_view()?;
        let w = self.runtime.world();
        if w.dom.class_name(grip.adornment) != "Handles" {
            return None;
        }
        let on = adorned(&w.dom, grip.adornment, |a| rook_lua::pivot_of(&w, a))?;
        let axis = on.turn * face.normal();
        let between = on.position - view.ray.origin;
        let lean = axis.dot(view.ray.dir);
        let spread = 1.0 - lean * lean;
        (spread > 1e-4).then(|| (lean * view.ray.dir.dot(between) - axis.dot(between)) / spread)
    }

    pub(super) fn adornments_move(&mut self, over_gui: bool) {
        for (grip, from) in self.input.adornments.held.clone() {
            if let Some(to) = self.drag_distance(grip)
                && let Some(face) = self.grip_item(grip)
            {
                self.fire(grip.adornment, "MouseDrag", (face, to - from));
            }
        }
        if over_gui {
            return;
        }
        let now = self.adornments_under_cursor();
        let old = std::mem::replace(&mut self.input.adornments.hovered, now.clone());
        for &grip in old.iter().filter(|g| !now.contains(g)) {
            if self.still_heard(grip) {
                self.fire_grip(grip, "MouseLeave");
            }
        }
        for &grip in now.iter().filter(|g| !old.contains(g)) {
            self.fire_grip(grip, "MouseEnter");
        }
    }

    fn still_heard(&self, grip: Grip) -> bool {
        let w = self.runtime.world();
        listens(&w.dom, grip.adornment)
            && adorned(&w.dom, grip.adornment, |a| rook_lua::pivot_of(&w, a)).is_some()
    }

    pub(super) fn adornments_button(&mut self, down: bool, gui_took: bool) -> bool {
        let under = if gui_took {
            Vec::new()
        } else {
            self.adornments_under_cursor()
        };
        if down {
            for &grip in &under {
                self.fire_grip(grip, "MouseButton1Down");
            }
            self.input.adornments.held = under
                .iter()
                .filter(|g| g.part.is_some())
                .map(|&g| (g, self.drag_distance(g).unwrap_or(0.0)))
                .collect();
            return under.iter().any(|g| g.part.is_some());
        }
        let held = std::mem::take(&mut self.input.adornments.held);
        for &(grip, _) in &held {
            self.fire_grip(grip, "MouseButton1Up");
        }
        for &grip in under.iter().filter(|g| g.part.is_none()) {
            self.fire_grip(grip, "MouseButton1Up");
        }
        !held.is_empty()
    }
}
