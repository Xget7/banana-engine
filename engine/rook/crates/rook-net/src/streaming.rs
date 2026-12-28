use std::collections::VecDeque;

use rook_dom::{Change, Dom, InstanceId};
use rook_reflection::PropertyId;
use rook_types::{Value, Vector3};
use rustc_hash::{FxHashMap, FxHashSet};

const CUBE: f32 = 64.0;
const KEPT_TIMES: f64 = 1.5;
const KEPT_FOR: f64 = 5.0;
const MANY_CUBES: i64 = 512;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Radii {
    pub min: f64,
    pub target: f64,
    pub opportunistic: bool,
}

impl Radii {
    pub fn read(dom: &Dom) -> Option<Self> {
        let workspace = dom.find_service("Workspace")?;
        if dom.bool_property(workspace, "StreamingEnabled") != Some(true) {
            return None;
        }
        let radius = |name, unset| dom.number_property(workspace, name).unwrap_or(unset);
        Some(Self {
            min: radius("StreamingMinRadius", 64.0),
            target: radius("StreamingTargetRadius", 1024.0),
            opportunistic: dom.enum_property(workspace, "StreamOutBehavior") == Some(2),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    low: [i32; 3],
    high: [i32; 3],
}

fn cube(at: f32) -> i32 {
    (at / CUBE).floor().clamp(-1.0e6, 1.0e6) as i32
}

fn touched(low: f32) -> i32 {
    -cube(-low) - 1
}

impl Span {
    fn around(point: Vector3, radius: i32) -> Self {
        let at = [cube(point.x()), cube(point.y()), cube(point.z())];
        Self {
            low: at.map(|c| c - radius),
            high: at.map(|c| c + radius),
        }
    }

    fn of(dom: &Dom, part: InstanceId) -> Option<Self> {
        let Some(Value::CFrame(frame)) = dom.property(part, Ids::get().moves[0]) else {
            return None;
        };
        let half = dom.vector3_property(part, "Size")? / 2.0;
        let turn = frame.rotation;
        let reach =
            turn.x_axis.abs() * half.x + turn.y_axis.abs() * half.y + turn.z_axis.abs() * half.z;
        let low = frame.position - reach;
        let high = frame.position + reach;
        Some(Self {
            low: [touched(low.x), touched(low.y), touched(low.z)],
            high: [cube(high.x), cube(high.y), cube(high.z)],
        })
    }

    fn meets(&self, other: &Self) -> bool {
        (0..3).all(|i| self.low[i] <= other.high[i] && other.low[i] <= self.high[i])
    }

    fn holds(&self, at: [i32; 3]) -> bool {
        (0..3).all(|i| self.low[i] <= at[i] && at[i] <= self.high[i])
    }

    fn cubes(&self) -> i64 {
        (0..3)
            .map(|i| i64::from(self.high[i] - self.low[i] + 1))
            .product()
    }

    fn each(self) -> impl Iterator<Item = [i32; 3]> {
        (self.low[0]..=self.high[0]).flat_map(move |x| {
            (self.low[1]..=self.high[1])
                .flat_map(move |y| (self.low[2]..=self.high[2]).map(move |z| [x, y, z]))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Entry {
    span: Span,
    unit: InstanceId,
    per_player: bool,
}

struct Ids {
    part: rook_reflection::ClassId,
    model: rook_reflection::ClassId,
    joint: [rook_reflection::ClassId; 2],
    moves: [PropertyId; 2],
    links: Vec<PropertyId>,
    mode: PropertyId,
}

impl Ids {
    fn get() -> &'static Self {
        static IDS: std::sync::LazyLock<Ids> = std::sync::LazyLock::new(|| {
            let db = rook_reflection::database();
            let class = |name| db.class_by_name(name).expect(name).id;
            let property =
                |class_name, name| db.find_property(class(class_name), name).expect(name).id;
            Ids {
                part: class("BasePart"),
                model: class("Model"),
                joint: [class("JointInstance"), class("WeldConstraint")],
                moves: [property("BasePart", "CFrame"), property("BasePart", "Size")],
                links: vec![
                    property("BasePart", "Anchored"),
                    property("JointInstance", "Part0"),
                    property("JointInstance", "Part1"),
                    property("JointInstance", "Enabled"),
                    property("WeldConstraint", "Part0"),
                    property("WeldConstraint", "Part1"),
                    property("WeldConstraint", "Enabled"),
                ],
                mode: property("Model", "ModelStreamingMode"),
            }
        });
        &IDS
    }
}

#[derive(Debug, Default)]
pub struct Index {
    cursor: u64,
    parts: FxHashMap<InstanceId, Entry>,
    cubes: FxHashMap<[i32; 3], Vec<InstanceId>>,
    wide: FxHashSet<InstanceId>,
    units: FxHashMap<InstanceId, Vec<InstanceId>>,
}

#[derive(Debug, Default)]
pub struct Changes {
    parts: Vec<InstanceId>,
    units: Vec<InstanceId>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty() && self.units.is_empty()
    }
}

impl Index {
    pub fn new(dom: &Dom) -> Self {
        let mut index = Self {
            cursor: dom.journal().end(),
            ..Self::default()
        };
        if let Some(workspace) = dom.find_service("Workspace") {
            let mut changes = Changes::default();
            for id in dom.descendants(workspace) {
                index.classify(dom, id, &mut changes);
            }
        }
        index
    }

    pub fn ingest(&mut self, dom: &Dom) -> Changes {
        let mut changes = Changes::default();
        let ids = Ids::get();
        let db = dom.database();
        let is = |id, class| dom.get(id).is_some_and(|i| db.is_a(i.class, class));
        for change in dom.journal().since(self.cursor) {
            match change {
                Change::Reparented { subtree, .. } => {
                    for &id in subtree {
                        self.classify(dom, id, &mut changes);
                        if ids.joint.iter().any(|&j| is(id, j)) {
                            for name in ["Part0", "Part1"] {
                                if let Some(part) = dom.ref_property(id, name) {
                                    changes.parts.push(part);
                                }
                            }
                        }
                    }
                }
                Change::Property { id, property } if ids.moves.contains(property) => {
                    if self.parts.contains_key(id) {
                        self.classify(dom, *id, &mut changes);
                    }
                }
                Change::Property { id, property } if ids.links.contains(property) => {
                    if self.parts.contains_key(id) {
                        changes.parts.push(*id);
                    }
                    for name in ["Part0", "Part1"] {
                        if let Some(part) = dom.ref_property(*id, name) {
                            changes.parts.push(part);
                        }
                    }
                }
                Change::Property { id, property }
                    if *property == ids.mode && is(*id, ids.model) =>
                {
                    for part in dom.descendants(*id) {
                        self.classify(dom, part, &mut changes);
                    }
                }
                _ => {}
            }
        }
        self.cursor = dom.journal().end();
        changes
    }

    fn entry(dom: &Dom, id: InstanceId) -> Option<Entry> {
        let ids = Ids::get();
        let db = dom.database();
        let instance = dom.get(id)?;
        if instance.is_destroyed() || !db.is_a(instance.class, ids.part) {
            return None;
        }
        if dom.class_name(id) == "Terrain" {
            return None;
        }
        let mut unit = id;
        let mut per_player = false;
        let mut inside = false;
        for above in dom.ancestors(id) {
            match dom.class_name(above) {
                "Workspace" => {
                    inside = true;
                    break;
                }
                "Camera" | "WorldModel" => return None,
                _ => {}
            }
            if dom.get(above).is_some_and(|i| db.is_a(i.class, ids.model)) {
                match dom.enum_property(above, "ModelStreamingMode") {
                    Some(1) => (unit, per_player) = (above, false),
                    Some(2) => return None,
                    Some(3) => (unit, per_player) = (above, true),
                    _ => {}
                }
            }
        }
        if !inside {
            return None;
        }
        Some(Entry {
            span: Span::of(dom, id)?,
            unit,
            per_player,
        })
    }

    fn classify(&mut self, dom: &Dom, id: InstanceId, changes: &mut Changes) {
        let new = Self::entry(dom, id);
        let old = self.parts.get(&id).copied();
        if old == new {
            return;
        }
        if let Some(old) = old {
            self.remove(id, old);
            changes.units.push(old.unit);
        }
        if let Some(new) = new {
            self.insert(id, new);
            changes.units.push(new.unit);
        }
        changes.parts.push(id);
    }

    fn insert(&mut self, id: InstanceId, entry: Entry) {
        if entry.span.cubes() > MANY_CUBES {
            self.wide.insert(id);
        } else {
            for at in entry.span.each() {
                self.cubes.entry(at).or_default().push(id);
            }
        }
        self.units.entry(entry.unit).or_default().push(id);
        self.parts.insert(id, entry);
    }

    fn remove(&mut self, id: InstanceId, entry: Entry) {
        if !self.wide.remove(&id) {
            for at in entry.span.each() {
                if let Some(held) = self.cubes.get_mut(&at) {
                    held.retain(|&p| p != id);
                    if held.is_empty() {
                        self.cubes.remove(&at);
                    }
                }
            }
        }
        if let Some(parts) = self.units.get_mut(&entry.unit) {
            parts.retain(|&p| p != id);
            if parts.is_empty() {
                self.units.remove(&entry.unit);
            }
        }
        self.parts.remove(&id);
    }

    fn entering(&self, new: &[Span], old: &[Span]) -> FxHashSet<InstanceId> {
        let mut found = FxHashSet::default();
        let fresh = |at: [i32; 3]| !old.iter().any(|s| s.holds(at));
        for span in new {
            if old.contains(span) {
                continue;
            }
            if span.cubes() <= self.cubes.len() as i64 {
                for at in span.each().filter(|&at| fresh(at)) {
                    found.extend(self.cubes.get(&at).into_iter().flatten());
                }
            } else {
                for (&at, parts) in &self.cubes {
                    if span.holds(at) && fresh(at) {
                        found.extend(parts);
                    }
                }
            }
            let wide = self.wide.iter().copied();
            found.extend(wide.filter(|p| self.parts[p].span.meets(span)));
        }
        found
    }
}

#[derive(Debug)]
pub struct HeldArea {
    wanted: Vec<Span>,
    persistent: FxHashSet<InstanceId>,
}

impl HeldArea {
    pub fn wants(&self, dom: &Dom, part: InstanceId) -> bool {
        let near =
            Span::of(dom, part).is_some_and(|span| self.wanted.iter().any(|s| s.meets(&span)));
        near || Index::entry(dom, part)
            .is_none_or(|e| e.per_player && self.persistent.contains(&e.unit))
    }
}

#[derive(Debug)]
pub struct Foci<'a> {
    pub focus: &'a [Vector3],
    pub around: &'a [Vector3],
    pub persistent: &'a FxHashSet<InstanceId>,
    pub now: f64,
}

#[derive(Debug)]
pub(crate) struct View {
    radii: Radii,
    wanted: Vec<Span>,
    kept: Vec<Span>,
    given: FxHashMap<InstanceId, Vec<InstanceId>>,
    count: FxHashMap<InstanceId, u32>,
    pub(crate) withheld: FxHashSet<InstanceId>,
    persistent: FxHashSet<InstanceId>,
    due: VecDeque<(f64, InstanceId)>,
    touched: Vec<InstanceId>,
    flipped: FxHashMap<InstanceId, bool>,
}

impl View {
    pub(crate) fn new(radii: Radii, index: &Index) -> Self {
        Self {
            radii,
            wanted: Vec::new(),
            kept: Vec::new(),
            given: FxHashMap::default(),
            count: FxHashMap::default(),
            withheld: index.units.keys().copied().collect(),
            persistent: FxHashSet::default(),
            due: VecDeque::new(),
            touched: Vec::new(),
            flipped: FxHashMap::default(),
        }
    }

    pub(crate) fn note(&mut self, index: &Index, changes: &Changes) {
        self.touched.extend_from_slice(&changes.parts);
        for &unit in &changes.units {
            let held = self.count.contains_key(&unit);
            if index.units.contains_key(&unit) && !held {
                self.withheld.insert(unit);
            } else {
                self.withheld.remove(&unit);
            }
        }
    }

    pub(crate) fn update(
        &mut self,
        dom: &Dom,
        index: &Index,
        foci: &Foci<'_>,
        companions: &mut dyn FnMut(InstanceId) -> Vec<InstanceId>,
    ) -> (Vec<InstanceId>, Vec<InstanceId>) {
        let cubes = |radius: f64| (radius / f64::from(CUBE)).floor().max(0.0) as i32;
        let (near, far) = (cubes(self.radii.min), cubes(self.radii.target));
        let beyond = cubes(self.radii.target * KEPT_TIMES);
        let spans = |radius| move |&p: &Vector3| Span::around(p, radius);
        let mut wanted: Vec<Span> = foci.focus.iter().map(spans(far)).collect();
        wanted.extend(foci.around.iter().map(spans(near)));
        let kept: Vec<Span> = (foci.focus.iter()).map(spans(beyond)).collect();
        let moved = wanted != self.wanted || kept != self.kept;
        let mut consider = std::mem::take(&mut self.touched);
        if *foci.persistent != self.persistent {
            let changed = self.persistent.symmetric_difference(foci.persistent);
            for unit in changed {
                consider.extend(index.units.get(unit).into_iter().flatten());
            }
            self.persistent.clone_from(foci.persistent);
        }
        if moved {
            consider.extend(index.entering(&wanted, &self.wanted));
            if self.radii.opportunistic {
                let old: Vec<Span> = self.kept.iter().chain(&self.wanted).copied().collect();
                let new: Vec<Span> = kept.iter().chain(&wanted).copied().collect();
                for part in index.entering(&old, &new) {
                    if self.given.contains_key(&part) {
                        self.due.push_back((foci.now + KEPT_FOR, part));
                    }
                }
            }
        }
        self.wanted = wanted;
        self.kept = kept;
        for part in consider {
            self.consider(dom, index, part, foci.now, companions);
        }
        while self.due.front().is_some_and(|&(at, _)| at <= foci.now) {
            let Some((_, part)) = self.due.pop_front() else {
                break;
            };
            if !index.parts.get(&part).is_some_and(|e| self.stays(e)) {
                self.give(index, part, Vec::new());
            }
        }
        let mut entered = Vec::new();
        let mut left = Vec::new();
        for (unit, was_withheld) in self.flipped.drain() {
            let is_withheld = self.withheld.contains(&unit);
            if was_withheld && !is_withheld {
                entered.push(unit);
            } else if !was_withheld && is_withheld {
                left.push(unit);
            }
        }
        let depth = |id: &InstanceId| dom.ancestors(*id).count();
        entered.sort_by_cached_key(|id| (depth(id), *id));
        left.sort_by_cached_key(|id| (std::cmp::Reverse(depth(id)), *id));
        (entered, left)
    }

    pub(crate) fn held_area(&self) -> HeldArea {
        HeldArea {
            wanted: self.wanted.clone(),
            persistent: self.persistent.clone(),
        }
    }

    pub(crate) fn wants(&self, index: &Index, part: InstanceId) -> bool {
        let Some(entry) = index.parts.get(&part) else {
            return true;
        };
        (entry.per_player && self.persistent.contains(&entry.unit))
            || self.wanted.iter().any(|s| s.meets(&entry.span))
    }

    fn stays(&self, entry: &Entry) -> bool {
        (entry.per_player && self.persistent.contains(&entry.unit))
            || (self.wanted.iter().chain(&self.kept)).any(|s| s.meets(&entry.span))
    }

    fn consider(
        &mut self,
        dom: &Dom,
        index: &Index,
        part: InstanceId,
        now: f64,
        companions: &mut dyn FnMut(InstanceId) -> Vec<InstanceId>,
    ) {
        let Some(entry) = index.parts.get(&part) else {
            self.give(index, part, Vec::new());
            return;
        };
        let held = self.given.contains_key(&part);
        let wanted = (entry.per_player && self.persistent.contains(&entry.unit))
            || self.wanted.iter().any(|s| s.meets(&entry.span));
        if !held && !wanted {
            return;
        }
        if held && self.radii.opportunistic && !self.stays(entry) {
            self.due.push_back((now + KEPT_FOR, part));
        }
        let mut units = vec![entry.unit];
        for other in companions(part) {
            units.extend(index.parts.get(&other).map(|e| e.unit));
        }
        for at in 0..units.len() {
            let above = dom.ancestors(units[at]);
            units.extend(above.filter_map(|a| index.parts.get(&a).map(|e| e.unit)));
        }
        units.sort_unstable();
        units.dedup();
        self.give(index, part, units);
    }

    fn give(&mut self, index: &Index, part: InstanceId, units: Vec<InstanceId>) {
        let old = if units.is_empty() {
            self.given.remove(&part)
        } else {
            self.given.insert(part, units.clone())
        };
        for unit in units {
            let count = self.count.entry(unit).or_default();
            *count += 1;
            if *count == 1 {
                let was = self.withheld.remove(&unit);
                self.flipped.entry(unit).or_insert(was);
            }
        }
        for unit in old.into_iter().flatten() {
            let Some(count) = self.count.get_mut(&unit) else {
                continue;
            };
            *count -= 1;
            if *count == 0 {
                self.count.remove(&unit);
                if index.units.contains_key(&unit) {
                    self.flipped.entry(unit).or_insert(false);
                    self.withheld.insert(unit);
                }
            }
        }
    }
}
