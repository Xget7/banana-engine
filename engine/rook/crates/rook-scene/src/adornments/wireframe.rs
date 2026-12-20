//! WireframeHandleAdornment: the lines scripts give it (`AddLine`,
//! `AddLines`, `AddPath`, emptied by `Clear`), which reach the scene as
//! effect calls.

use rustc_hash::FxHashMap;

use glam::Quat;
use rook_lua::EffectCall;
use rook_types::PartShape;

use super::handle_adornment::{line_pixels, shaded, shift};
use super::*;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WireText {
    pub(crate) point: Vec3,
    pub(crate) text: String,
    pub(crate) size: f32,
}

#[derive(Debug, Default)]
pub(crate) struct WireArt {
    pub(crate) lines: FxHashMap<InstanceId, Vec<[Vec3; 2]>>,
    pub(crate) texts: FxHashMap<InstanceId, Vec<WireText>>,
}

impl WireArt {
    pub(crate) fn clear(&mut self, id: InstanceId) {
        self.lines.remove(&id);
        self.texts.remove(&id);
    }
}

pub(crate) fn note_calls(
    dom: &Dom,
    art: &mut WireArt,
    calls: &[(InstanceId, EffectCall)],
) -> Vec<InstanceId> {
    let mut changed = Vec::new();
    for (id, call) in calls {
        let id = *id;
        if dom.class_name(id) != "WireframeHandleAdornment" {
            continue;
        }
        match call {
            EffectCall::Line(from, to) => art.lines.entry(id).or_default().push([*from, *to]),
            EffectCall::Text { point, text, size } => {
                art.texts.entry(id).or_default().push(WireText {
                    point: *point,
                    text: text.clone(),
                    size: *size,
                });
            }
            EffectCall::Clear => art.clear(id),
            _ => continue,
        }
        if let Some(part) = dom.ref_property(id, "Adornee")
            && !changed.contains(&part)
        {
            changed.push(part);
        }
    }
    changed
}

/// One WireframeHandleAdornment on a part of `size`: its lines, placed by
/// its `CFrame` (and `SizeRelativeOffset`) like the other
/// HandleAdornments, its points scaled by `Scale` (Inference).
///
/// Measured in Studio 0.742 (2026-10-20): one pixel across in `Color3`,
/// without light, whatever its `Thickness` (1 and 5 drew alike), hidden
/// by parts in front; it draws nothing until a script adds lines.
pub(super) fn wireframe(
    dom: &Dom,
    id: InstanceId,
    size: Vec3,
    art: &WireArt,
) -> Vec<(PartInstance, Pose)> {
    let Some(lines) = art.lines.get(&id) else {
        return Vec::new();
    };
    let cf = dom.cframe_property(id, "CFrame").unwrap_or_default();
    let scale = dom.vector3_property(id, "Scale").unwrap_or(Vec3::ONE);
    let shift = shift(dom, id, size);
    let base = line_pixels(piece(dom, id, DrawShape::Part(PartShape::Block)), 1.0);
    let mut out = Vec::new();
    for &[from, to] in lines {
        let placed = |v: Vec3| cf.position + cf.rotation * (v * scale);
        let (p, q) = (placed(from), placed(to));
        let length = p.distance(q);
        if length <= 0.0 {
            continue;
        }
        let line = PartInstance {
            size: Vec3::new(1.0, 1.0, length),
            ..base
        };
        let pose = Pose {
            offset: shift + (p + q) * 0.5,
            turn: Mat3::from_quat(Quat::from_rotation_arc(Vec3::Z, (q - p) / length)),
        };
        out.extend(shaded(dom, id, line, pose));
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlacedText {
    pub(crate) anchor: Vec3,
    pub(crate) text: String,
    pub(crate) size: f32,
    pub(crate) color: [f32; 3],
    pub(crate) transparency: f32,
}

pub(crate) fn placed_texts(dom: &Dom, art: &WireArt) -> Vec<PlacedText> {
    let mut out = Vec::new();
    let mut ids: Vec<InstanceId> = art.texts.keys().copied().collect();
    ids.sort_unstable();
    for id in ids {
        let texts = &art.texts[&id];
        if !super::shown(dom, id) {
            continue;
        }
        let Some(part) = dom.ref_property(id, "Adornee") else {
            continue;
        };
        let (Some(size), Some(part_cf)) =
            (dom.vector3_property(part, "Size"), dom.drawn_cframe(part))
        else {
            continue;
        };
        let local_cf = dom.cframe_property(id, "CFrame").unwrap_or_default();
        let scale = dom.vector3_property(id, "Scale").unwrap_or(Vec3::ONE);
        let shift = shift(dom, id, size);
        let color = super::color(dom, id, "Color3");
        let transparency = dom.float_property(id, "Transparency").unwrap_or(0.0);
        for text in texts {
            let local = local_cf.position + local_cf.rotation * (text.point * scale);
            out.push(PlacedText {
                anchor: part_cf.position + part_cf.rotation * (shift + local),
                text: text.text.clone(),
                size: text.size,
                color,
                transparency,
            });
        }
    }
    out
}
