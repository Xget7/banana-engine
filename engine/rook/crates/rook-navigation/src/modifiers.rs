use std::sync::{Arc, LazyLock};

use glam::{IVec2, Vec3, Vec3Swizzles};
use rook_dom::{Dom, InstanceId};
use rook_physics::in_workspace_world;
use rook_reflection::{ClassId, database};
use rustc_hash::FxHashMap;

use super::geometry::{NavigationRegion, SnapshotPart, lies_on};
use super::mesh::TILE;

const CLASS: &str = "PathfindingModifier";
pub(super) const ENCLOSED: f32 = 1.0;

#[derive(Clone, Debug)]
pub(super) struct Modifier {
    part: SnapshotPart,
    label: Option<Arc<str>>,
    passes: bool,
    solid: bool,
}

fn class() -> ClassId {
    static ID: LazyLock<ClassId> = LazyLock::new(|| {
        database()
            .class_by_name(CLASS)
            .expect("PathfindingModifier")
            .id
    });
    *ID
}

pub(super) fn track(dom: &mut Dom) {
    dom.track_class(class());
}

pub(super) fn passes_through(dom: &Dom, part: InstanceId) -> bool {
    dom.each_of(class()).next().is_some()
        && dom
            .children(part)
            .iter()
            .any(|&child| dom.is_a_class(child, class()) && lets_through(dom, child))
}

fn lets_through(dom: &Dom, modifier: InstanceId) -> bool {
    dom.bool_property(modifier, "PassThrough") == Some(true)
}

#[derive(Clone, Debug)]
pub(super) struct Built {
    part: InstanceId,
    label: Option<Arc<str>>,
    passes: bool,
}

#[derive(Debug, Default)]
pub(super) struct Remembered(FxHashMap<InstanceId, Built>);

impl Remembered {
    pub(super) fn note(&mut self, dom: &Dom) {
        self.0
            .retain(|&id, built| !dom.is_destroyed(built.part) && removed(dom, id, built));
        if let Some(workspace) = dom.find_service("Workspace") {
            self.0.extend(
                dom.each_of(class())
                    .filter_map(|id| Some((id, built(dom, workspace, id)?)))
                    .filter(|(_, built)| built.passes),
            );
        }
    }

    pub(super) fn kept(&self, dom: &Dom) -> Vec<(InstanceId, Built)> {
        let Some(workspace) = dom.find_service("Workspace") else {
            return Vec::new();
        };
        self.0
            .iter()
            .filter(|&(&id, built)| {
                !dom.is_destroyed(built.part)
                    && removed(dom, id, built)
                    && in_workspace_world(dom, workspace, built.part)
            })
            .map(|(&id, built)| (id, built.clone()))
            .collect()
    }

    pub(super) fn any(&self) -> bool {
        !self.0.is_empty()
    }

    pub(super) fn rebuild(&mut self, dom: &Dom, tiles: &[(IVec2, IVec2)]) {
        self.0.retain(|&id, built| {
            !removed(dom, id, built)
                || columns(dom, built.part).is_some_and(|(lo, hi)| {
                    !tiles
                        .iter()
                        .any(|&(from, to)| lo.cmple(to).all() && from.cmple(hi).all())
                })
        });
    }
}

fn removed(dom: &Dom, modifier: InstanceId, built: &Built) -> bool {
    dom.is_destroyed(modifier) || dom.parent(modifier) != Some(built.part)
}

fn built(dom: &Dom, workspace: InstanceId, modifier: InstanceId) -> Option<Built> {
    let part = dom.parent(modifier)?;
    if !dom.is_a(part, "BasePart") || !in_workspace_world(dom, workspace, part) {
        return None;
    }
    let collides = dom.bool_property(part, "CanCollide") != Some(false);
    let label = dom
        .string_property(modifier, "Label")
        .filter(|label| !label.is_empty() || !collides);
    let passes = lets_through(dom, modifier);
    (label.is_some() || passes).then(|| Built {
        part,
        label: label.map(Arc::from),
        passes,
    })
}

pub(super) fn tiles(lo: Vec3, hi: Vec3) -> (IVec2, IVec2) {
    let column = |at: Vec3| (at.xz() / TILE as f32).floor().as_ivec2();
    (column(lo), column(hi))
}

pub(super) fn columns(dom: &Dom, part: InstanceId) -> Option<(IVec2, IVec2)> {
    let at = dom.cframe_property(part, "CFrame")?;
    let reach = at.box_reach(dom.vector3_property(part, "Size")?);
    Some(tiles(at.position - reach, at.position + reach))
}

pub(super) fn openings(dom: &Dom, kept: &[(InstanceId, Built)]) -> Vec<Modifier> {
    let mut found = capture(dom, None, kept);
    found.retain(|modifier| modifier.passes);
    found
}

pub(super) fn capture(
    dom: &Dom,
    region: Option<NavigationRegion>,
    kept: &[(InstanceId, Built)],
) -> Vec<Modifier> {
    let Some(workspace) = dom.find_service("Workspace") else {
        return Vec::new();
    };
    let live = dom
        .each_of(class())
        .filter_map(|id| Some((id, built(dom, workspace, id)?)));
    let mut found: Vec<(InstanceId, Modifier)> = live
        .chain(kept.iter().cloned())
        .filter_map(|(id, built)| {
            let part = built.part;
            let collides = dom.bool_property(part, "CanCollide") != Some(false);
            let opened = passes_through(dom, part)
                || kept
                    .iter()
                    .any(|(_, kept)| kept.passes && kept.part == part);
            let modifier = Modifier {
                part: match region {
                    Some(region) => SnapshotPart::capture_in(dom, part, region, false)?,
                    None => SnapshotPart::capture(dom, part),
                },
                label: built.label,
                passes: built.passes,
                solid: collides && !opened,
            };
            Some((id, modifier))
        })
        .collect();
    found.sort_by(|(a, first), (b, second)| {
        first
            .solid
            .cmp(&second.solid)
            .then_with(|| first.priority().total_cmp(&second.priority()))
            .then_with(|| first.label.cmp(&second.label))
            .then_with(|| a.cmp(b))
    });
    found.into_iter().map(|(_, modifier)| modifier).collect()
}

impl Modifier {
    pub(super) fn part(&self) -> &SnapshotPart {
        &self.part
    }

    pub(super) fn label(&self) -> Option<&Arc<str>> {
        self.label.as_ref()
    }

    pub(super) fn paves(&self, part: InstanceId) -> bool {
        self.solid && self.part.id == part
    }

    pub(super) fn is_solid(&self) -> bool {
        self.solid
    }

    fn priority(&self) -> f32 {
        let volume = (self.part.hi - self.part.lo).element_product();
        if self.solid { volume } else { -volume }
    }

    pub(super) fn opening(&self) -> Option<&SnapshotPart> {
        self.passes.then_some(&self.part)
    }

    pub(super) fn passes(&self, part: InstanceId) -> bool {
        self.passes && self.part.id == part
    }

    pub(super) fn covers(&self, other: &Self) -> bool {
        self.label.is_some()
            && self.part.lo.cmple(other.part.lo).all()
            && other.part.hi.cmple(self.part.hi).all()
    }

    pub(super) fn encloses(&self, lo: Vec3, hi: Vec3) -> bool {
        self.passes
            && (self.part.lo - ENCLOSED).cmple(lo).all()
            && hi.cmple(self.part.hi + ENCLOSED).all()
            && hi.y > self.part.lo.y + ENCLOSED
    }

    pub(super) fn bounds(&self) -> (Vec3, Vec3) {
        (self.part.lo, self.part.hi)
    }

    pub(super) fn marks(&self, point: Vec3) -> bool {
        let (lo, hi) = (self.part.lo, self.part.hi);
        let top = point.y.ceil();
        let level = lies_on(hi.y, point.y) || !self.solid && lo.y.floor() <= top && top <= hi.y;
        level
            && self
                .part
                .upright_reaches_point(point.xz())
                .unwrap_or_else(|| {
                    lo.xz().cmple(point.xz()).all() && point.xz().cmplt(hi.xz()).all()
                })
    }
}
