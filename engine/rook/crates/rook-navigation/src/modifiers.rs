use std::sync::{Arc, LazyLock};

use glam::{Vec3, Vec3Swizzles};
use rook_dom::{Dom, InstanceId};
use rook_physics::in_workspace_world;
use rook_reflection::{ClassId, database};

use super::geometry::{NavigationRegion, SnapshotPart, lies_on};

const CLASS: &str = "PathfindingModifier";
const ENCLOSED: f32 = 1.0;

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

pub(super) fn openings(dom: &Dom) -> Vec<Modifier> {
    let mut found = capture(dom, None);
    found.retain(|modifier| modifier.passes);
    found
}

pub(super) fn capture(dom: &Dom, region: Option<NavigationRegion>) -> Vec<Modifier> {
    let Some(workspace) = dom.find_service("Workspace") else {
        return Vec::new();
    };
    let mut found: Vec<(InstanceId, Modifier)> = dom
        .each_of(class())
        .filter_map(|id| {
            let part = dom.parent(id)?;
            if !dom.is_a(part, "BasePart") || !in_workspace_world(dom, workspace, part) {
                return None;
            }
            let collides = dom.bool_property(part, "CanCollide") != Some(false);
            let label = dom
                .string_property(id, "Label")
                .filter(|label| !label.is_empty() || !collides);
            let passes = lets_through(dom, id);
            if label.is_none() && !passes {
                return None;
            }
            let modifier = Modifier {
                part: match region {
                    Some(region) => SnapshotPart::capture_in(dom, part, region, false)?,
                    None => SnapshotPart::capture(dom, part),
                },
                label: label.map(Arc::from),
                passes,
                solid: collides && !passes_through(dom, part),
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

    pub(super) fn marks(&self, point: Vec3) -> bool {
        let (lo, hi) = (self.part.lo, self.part.hi);
        let top = point.y.ceil();
        let level = lies_on(hi.y, point.y) || !self.solid && lo.y.floor() <= top && top <= hi.y;
        level
            && self
                .part
                .upright_reaches_point(point.xz())
                .unwrap_or_else(|| {
                    lo.xz().cmple(point.xz()).all() && point.xz().cmple(hi.xz()).all()
                })
    }
}
