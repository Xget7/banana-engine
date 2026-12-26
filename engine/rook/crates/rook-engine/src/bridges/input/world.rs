use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_reflection::database;
use rook_types::{CFrame, Value, Vector3};

use super::{ClickEvent, ClickKind, gui_point};
use crate::DataModel;

/// How far the mouse looks for a target.
pub(super) const MOUSE_RANGE: f32 = 2048.0;

/// How far along its ray `Mouse.Hit` sits when the ray hits nothing (measured
/// in Studio 0.746, as [`MOUSE_RANGE`] is).
const MOUSE_MISS: f32 = 10_000.0;

/// A DragDetector under the cursor and the click ray that starts its drag.
pub(super) struct DragPick {
    pub(super) detector: InstanceId,
    pub(super) clicked_part: InstanceId,
    pub(super) ray: rook_types::Ray,
    pub(super) view_frame: CFrame,
    pub(super) hit_frame: CFrame,
}

/// Where the mouse looked from: everything its properties follow.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    camera: CFrame,
    dir: Vec3,
    cursor: (f32, f32),
    viewport: (u32, u32),
    target_filter: Option<InstanceId>,
    /// The local player's Character, which the mouse looks through.
    character: Option<InstanceId>,
    /// [`rook_physics::Physics::generation`].
    world: u64,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Under {
    look: Look,
    hit: Option<rook_physics::Hit>,
    click_hit: Option<rook_physics::Hit>,
}

impl Under {
    pub(super) fn names(&self, id: InstanceId) -> bool {
        self.look.target_filter == Some(id)
            || [&self.hit, &self.click_hit]
                .into_iter()
                .flatten()
                .any(|h| h.part == id)
    }
}

impl DataModel {
    /// The ray from the camera through the cursor (unit direction), the
    /// same as `Camera:ViewportPointToRay` but starting at the camera.
    pub(super) fn mouse_ray(&self) -> Option<(Vec3, Vec3, CFrame)> {
        let mouse = self.runtime.world().input.mouse;
        self.window_ray(mouse)
    }

    pub(super) fn window_ray(&self, (x, y): (f32, f32)) -> Option<(Vec3, Vec3, CFrame)> {
        let camera = self.current_camera()?;
        let w = self.runtime.world();
        let (vw, vh) = self.input.viewport;
        let lens = rook_lua_characters::Lens {
            viewport: glam::Vec2::new(vw as f32, vh as f32),
            ..rook_lua_characters::Lens::of(&w.dom, camera)
        };
        let (_, dir) = rook_lua_characters::viewport_ray(&lens, x, y);
        Some((lens.cframe.position, dir, lens.cframe))
    }

    /// Update Mouse.Hit, Target and the rest from the cursor and camera,
    /// and track which ClickDetector is under the cursor. Returns it.
    ///
    /// The mouse looks again, and writes what changed, only when the
    /// camera, the cursor, the window, its TargetFilter or the world
    /// queries see changed. Measured: Mouse
    /// fires no Changed for any of these (Studio 0.744, moving the cursor
    /// and the camera), so they're written without signals, as physics
    /// writes parts.
    pub(crate) fn refresh_mouse(&mut self, clicks: &mut Vec<ClickEvent>) -> Option<InstanceId> {
        let mouse = self.mouse_object()?;
        // The camera may have been replaced since the window last resized.
        self.sync_viewport_size();
        let (origin, dir, camera) = self.mouse_ray()?;
        let (hit, click_hit, looked) = {
            let mut w = self.runtime.world_mut();
            let w = &mut *w;
            let target_filter = w.dom.ref_property(mouse, "TargetFilter");
            let character = (w.dom.local_player()).and_then(|p| w.dom.ref_property(p, "Character"));
            w.physics.sync(&mut w.dom);
            let look = Look {
                camera,
                dir,
                cursor: w.input.mouse,
                viewport: self.input.viewport,
                target_filter,
                character,
                world: w.physics.generation(),
            };
            match self.input.under {
                Some(under) if under.look == look => (under.hit, under.click_hit, false),
                _ => {
                    #[cfg(test)]
                    {
                        self.input.looks += 1;
                    }
                    // TargetFilter and the local player's whole Character
                    // model are ignored (measured: a click passes through
                    // one's own body, accessories and any part put in the
                    // model, from any camera, but not an NPC's); otherwise
                    // the mouse sees what legacy rays see:
                    // parts without CanCollide and see-through ones, not
                    // those without CanQuery either (measured). Their
                    // collision group's rule is Inference.
                    let filter = rook_physics::Filter::legacy_ray(
                        target_filter.into_iter().chain(character),
                        false,
                    );
                    let hit = w
                        .physics
                        .raycast(&mut w.dom, origin, dir * MOUSE_RANGE, &filter);
                    // Clicks pass through invisible parts that don't
                    // collide; the same TargetFilter applying is Inference.
                    // The same ray, unless what it hit is such a part: only
                    // then is there something else to find.
                    let through = hit.is_some_and(|h| w.physics.is_invisible_ghost(&w.dom, h.part));
                    let click_hit = if through {
                        let clicks = rook_physics::Filter {
                            skip_invisible_ghosts: true,
                            ..filter
                        };
                        (w.physics).raycast(&mut w.dom, origin, dir * MOUSE_RANGE, &clicks)
                    } else {
                        hit
                    };
                    self.input.under = Some(Under {
                        look,
                        hit,
                        click_hit,
                    });
                    (hit, click_hit, true)
                }
            }
        };
        if looked {
            let hit = hit.map(|h| (h.part, h.position));
            // A held Tool's Mouse sees what the PlayerMouse does (Inference:
            // its own TargetFilter isn't applied).
            for m in self.mice() {
                self.write_mouse(m, (origin, dir, camera), hit);
            }
        }

        // Measured: a detector's hover goes on under an Active GUI object.
        let from = self.character_position().unwrap_or(origin);
        let detector = click_hit.and_then(|h| self.detector_for(h.part, from.distance(h.position)));
        if detector != self.input.hover && !self.gui_holds_hover() && !self.cursor_leaving() {
            if let Some(old) = self.input.hover {
                clicks.push(ClickEvent {
                    detector: old,
                    kind: ClickKind::HoverLeave,
                });
            }
            if let Some(new) = detector {
                clicks.push(ClickEvent {
                    detector: new,
                    kind: ClickKind::HoverEnter,
                });
            }
            self.input.hover = detector;
        }
        detector
    }

    fn cursor_leaving(&self) -> bool {
        let w = self.runtime.world();
        w.input.virtual_events.iter().any(|event| {
            matches!(*event, rook_lua::VirtualInputEvent::MouseMove { x, y } if (x, y) != w.input.mouse)
        })
    }

    pub(super) fn detector_at(&self, at: (f32, f32)) -> Option<InstanceId> {
        self.sync_viewport_size();
        let (origin, dir, _) = self.window_ray(at)?;
        let hit = {
            let mut w = self.runtime.world_mut();
            let w = &mut *w;
            let character = (w.dom.local_player()).and_then(|p| w.dom.ref_property(p, "Character"));
            w.physics.sync(&mut w.dom);
            let filter = rook_physics::Filter {
                skip_invisible_ghosts: true,
                ..rook_physics::Filter::legacy_ray(character, false)
            };
            (w.physics).raycast(&mut w.dom, origin, dir * MOUSE_RANGE, &filter)?
        };
        let from = self.character_position().unwrap_or(origin);
        self.detector_for(hit.part, from.distance(hit.position))
    }

    /// Write the Mouse's properties for the ray `(origin, dir)` from
    /// `camera` and what it hit; the DOM keeps values that didn't change.
    fn write_mouse(
        &self,
        mouse: InstanceId,
        (origin, dir, camera): (Vec3, Vec3, CFrame),
        hit: Option<(InstanceId, Vec3)>,
    ) {
        let point = hit.map_or(origin + dir * MOUSE_MISS, |(_, at)| at);
        let mut w = self.runtime.world_mut();
        let (mx, my) = gui_point(w.input.mouse);
        let (vw, vh) = self.input.viewport;
        let vh = (vh as f32 - rook_gui::GUI_INSET).max(0.0);
        let hit_cf = CFrame {
            position: point,
            rotation: camera.rotation,
        };
        let ray = rook_types::Ray::new(Vector3(origin).into(), Vector3(dir).into());
        let face = surface_of(&w.dom, hit);
        let values = [
            ("TargetSurface", face),
            ("Hit", Value::CFrame(hit_cf)),
            ("Origin", Value::CFrame(camera)),
            ("Target", Value::Ref(hit.map(|(part, _)| part.to_ref()))),
            ("X", Value::Int32(mx as i32)),
            ("Y", Value::Int32(my as i32)),
            ("ViewSizeX", Value::Int32(vw as i32)),
            ("ViewSizeY", Value::Int32(vh as i32)),
            ("UnitRay", Value::Ray(ray)),
        ];
        for (name, value) in values {
            if let Err(e) = w.dom.set_property_by_name(mouse, name, value) {
                tracing::warn!("setting Mouse.{name} failed: {e}");
            }
        }
    }

    /// Where the local player's character is: its root part.
    fn character_position(&self) -> Option<glam::Vec3> {
        let w = self.runtime.world();
        let dom = &w.dom;
        let root = rook_lua::character_root(dom, dom.local_player()?)?;
        Some(dom.cframe_property(root, "CFrame")?.position)
    }

    /// The DragDetector under the cursor and the click ray that would start
    /// a drag on it.
    pub(super) fn drag_pick(&self) -> Option<DragPick> {
        let under = self.input.under?;
        let hit = under.click_hit?;
        let look = under.look;
        let detector = {
            let w = self.runtime.world();
            let dom = &w.dom;
            let is_detector = |id: InstanceId| {
                dom.class_name(id) == "DragDetector"
                    && dom.get(id).is_some()
                    && !dom.is_destroyed(id)
                    && dom.bool_property(id, "Enabled") != Some(false)
            };
            let find = |owner: InstanceId| {
                dom.children(owner)
                    .iter()
                    .copied()
                    .find(|&child| is_detector(child))
            };
            find(hit.part).or_else(|| {
                dom.ancestors(hit.part)
                    .filter(|&a| dom.is_a(a, "Model"))
                    .find_map(find)
            })?
        };
        let ray = rook_types::Ray::new(
            rook_types::Vector3(look.camera.position).into(),
            rook_types::Vector3(look.dir).into(),
        );
        let hit_frame = CFrame {
            position: hit.position,
            rotation: look.camera.rotation,
        };
        Some(DragPick {
            detector,
            clicked_part: hit.part,
            ray,
            view_frame: look.camera,
            hit_frame,
        })
    }

    /// The ClickDetector that handles clicks on `part`: one inside the part,
    /// or inside the nearest Model containing it, if within its
    /// MaxActivationDistance, from the character (creator-docs
    /// ClickDetector.MaxActivationDistance), or the camera without one.
    fn detector_for(&self, part: InstanceId, distance: f32) -> Option<InstanceId> {
        let w = self.runtime.world();
        let dom = &w.dom;
        let find = |owner: InstanceId| dom.find_first_child_of_class(owner, "ClickDetector");
        let detector = find(part).or_else(|| {
            dom.ancestors(part)
                .filter(|a| dom.is_a(*a, "Model"))
                .find_map(find)
        })?;
        let max = dom
            .float_property(detector, "MaxActivationDistance")
            .unwrap_or(32.0);
        (distance <= max).then_some(detector)
    }
}

fn surface_of(dom: &Dom, hit: Option<(InstanceId, Vec3)>) -> Value {
    let face = hit.and_then(|(part, at)| {
        let frame = dom.cframe_property(part, "CFrame")?;
        let size = dom.vector3_property(part, "Size")?;
        let reach = (frame.rotation.transpose() * (at - frame.position) / size).to_array();
        let axis = (0..3).max_by(|&a, &b| reach[a].abs().total_cmp(&reach[b].abs()))?;
        let faces = if reach[axis] < 0.0 {
            ["Left", "Bottom", "Front"]
        } else {
            ["Right", "Top", "Back"]
        };
        Some(faces[axis])
    });
    let normal = database()
        .enum_by_name("NormalId")
        .and_then(|normals| normals.item_value(face.unwrap_or("Right")));
    Value::Enum(normal.unwrap_or_default())
}
