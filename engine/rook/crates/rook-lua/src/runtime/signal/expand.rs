use rook_dom::{Change, Dom, InstanceId};
use rook_reflection::PropertyId;

use super::connections::team_of;
use super::{SignalKey, SignalKind, Signals};
use crate::api::methods::instances::collections::{Collections, LEGACY_CLASSES};

/// Arguments of a firing, before conversion to Lua values.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FireArgs {
    None,
    Instance(InstanceId),
    /// `AncestryChanged(child, parent)`.
    Ancestry {
        child: InstanceId,
        parent: Option<InstanceId>,
    },
    /// `Changed(property)`. ValueBase objects pass the new value instead;
    /// the Lua layer handles that.
    Property(PropertyId),
    Item(InstanceId, &'static str),
    Tag(String),
    Attribute(String),
    /// `Humanoid.HealthChanged(health)`, for a change of this property,
    /// which only applies when it's the health.
    Health(PropertyId),
    /// `Tool.Equipped(mouse)`: a new Mouse for the Tool.
    Mouse,
    SkyChanged(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Firing {
    pub key: SignalKey,
    pub args: FireArgs,
}

/// One thing a journal entry causes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Step {
    Fire(Firing),
    /// Run this script.
    Start(InstanceId),
}

struct Steps<'a, H> {
    signals: &'a Signals<H>,
    collections: &'a Collections,
    out: Vec<Step>,
}

impl<H: Clone> Steps<'_, H> {
    fn fire(&mut self, instance: InstanceId, kind: SignalKind, args: FireArgs) {
        let key = SignalKey { instance, kind };
        if self.heard(&key) {
            self.out.push(Step::Fire(Firing { key, args }));
        }
    }

    fn heard(&self, key: &SignalKey) -> bool {
        self.signals.has_connections(key)
            || matches!(key.kind, SignalKind::Event(event)
                if self.collections.listens(key.instance, event))
    }

    fn start(&mut self, scripts: &[InstanceId]) {
        self.out.extend(scripts.iter().copied().map(Step::Start));
    }
}

fn local_tool<H: Clone>(
    dom: &Dom,
    steps: &mut Steps<'_, H>,
    tool: InstanceId,
    holder: Option<InstanceId>,
    event: &'static str,
) {
    let local = dom
        .local_player()
        .and_then(|player| dom.ref_property(player, "Character"));
    if holder == local
        && local.is_some()
        && let Some(service) = dom.find_service("ContextActionService")
    {
        steps.fire(service, SignalKind::Event(event), FireArgs::Instance(tool));
    }
}

fn team_changed<H: Clone>(change: &Change, dom: &Dom, steps: &mut Steps<'_, H>) {
    let player = match change {
        Change::Property { id, property }
            if matches!(dom.database().property(*property).name, "Team" | "Neutral") =>
        {
            *id
        }
        Change::Reparented { id, .. } => *id,
        _ => return,
    };
    if dom.class_name(player) != "Player" {
        return;
    }
    let now = team_of(dom, player);
    let was = steps.signals.change_team(player, now);
    if was == now {
        return;
    }
    for (team, event) in [(was, "PlayerRemoved"), (now, "PlayerAdded")] {
        if let Some(team) = team {
            steps.fire(team, SignalKind::Event(event), FireArgs::Instance(player));
        }
    }
}

fn item_changed<H: Clone>(change: &Change, signals: &Signals<H>, dom: &Dom, out: &mut Vec<Firing>) {
    let Change::Property { id, property } = *change else {
        return;
    };
    let key = SignalKey::event(dom.root(), "ItemChanged");
    if !signals.has_connections(&key) || !dom.is_ancestor_of(dom.root(), id) {
        return;
    }
    let stored = dom.database().property(property).name;
    let names: &[&'static str] = match stored {
        "Color" if dom.is_a(id, "BasePart") => &["BrickColor", "Color"],
        "Size" if dom.is_a(id, "BasePart") => &["AssemblyMass", "Mass", "Size"],
        "CFrame" if dom.is_a(id, "BasePart") => &[
            "AssemblyCenterOfMass",
            "CFrame",
            "Orientation",
            "Position",
            "Rotation",
        ],
        _ => {
            let name = crate::api::properties::view_name(dom, id, stored);
            let hidden = name == stored
                && dom.database().property(property).scriptability
                    == rook_reflection::Scriptability::None;
            if !hidden {
                out.push(Firing {
                    key,
                    args: FireArgs::Item(id, name),
                });
            }
            return;
        }
    };
    out.extend(names.iter().map(|&name| Firing {
        key: key.clone(),
        args: FireArgs::Item(id, name),
    }));
}

fn lighting_changed<H: Clone>(
    change: &Change,
    signals: &Signals<H>,
    dom: &Dom,
    out: &mut Vec<Firing>,
) {
    match change {
        Change::Property { .. } | Change::Reparented { .. } => {}
        _ => return,
    }
    let Some(lighting) = dom.find_service("Lighting") else {
        return;
    };
    let key = SignalKey::event(lighting, "LightingChanged");
    if !signals.has_connections(&key) {
        return;
    }
    let mut fire = |sky_changed: bool| {
        out.push(Firing {
            key: key.clone(),
            args: FireArgs::SkyChanged(sky_changed),
        });
    };
    match change {
        Change::Property { id, property } => {
            let name = dom.database().property(*property).name;
            if *id == lighting {
                if !matches!(name, "GlobalShadows" | "FogColor" | "FogStart" | "FogEnd") {
                    fire(false);
                }
            } else if dom.parent(*id) == Some(lighting) {
                match dom.class_name(*id) {
                    "Sky" if name != "Parent" => fire(name != "SkyboxOrientation"),
                    "Atmosphere" if name != "Parent" => fire(false),
                    _ => {}
                }
            }
        }
        Change::Reparented {
            id,
            old_parent,
            new_parent,
            ..
        } => {
            let under_lighting = |parent: &Option<InstanceId>| *parent == Some(lighting);
            if dom.class_name(*id) == "Sky"
                && (under_lighting(old_parent) || under_lighting(new_parent))
            {
                fire(true);
            }
        }
        _ => {}
    }
}

fn poses_silently(dom: &Dom, id: InstanceId, property: PropertyId) -> bool {
    dom.class_name(id) == "AnimationConstraint"
        && dom.database().property(property).name == "Transform"
}

fn holds_geometry(dom: &Dom, property: PropertyId) -> bool {
    let db = dom.database();
    let property = db.property(property);
    (property.name == "Content" && db.class(property.owner).name == "PartOperation")
        || matches!(
            property.name,
            "MeshData"
                | "MeshData2"
                | "ChildData"
                | "ChildData2"
                | "PhysicalConfigData"
                | "PhysicsData"
                | "TriangleCount"
        )
}

fn legacy_items<H: Clone>(
    dom: &Dom,
    steps: &mut Steps<H>,
    old_ancestors: &[InstanceId],
    new_ancestors: &[InstanceId],
    subtree: &[InstanceId],
) {
    let root = dom.root();
    let event = match (old_ancestors.contains(&root), new_ancestors.contains(&root)) {
        (false, true) => "ItemAdded",
        (true, false) => "ItemRemoved",
        _ => return,
    };
    let Some(service) = dom.find_service("CollectionService") else {
        return;
    };
    if !steps.heard(&SignalKey::event(service, event)) {
        return;
    }
    for &id in subtree {
        if LEGACY_CLASSES.contains(&dom.class_name(id)) {
            steps.fire(service, SignalKind::Event(event), FireArgs::Instance(id));
        }
    }
}

/// What one journal entry causes, in order: the firings of signals with
/// connections, and the start of each script in `starts`.
///
/// Order within a move, observed in Studio 0.741.19 and 0.743 (conformance
/// cases `signals/reparent_order` and `signals/destroy_order`):
/// `DescendantRemoving` before the move (its own journal entries, per
/// descendant in pre-order, nearest ancestor first), then `ChildRemoved`,
/// `DescendantAdded`, `ChildAdded`, and `AncestryChanged` on the subtree in
/// post-order (children before their parent); the `Parent` property change
/// follows as its own journal entry. `DescendantAdded` before `ChildAdded`
/// is from Studio 0.751 (engine test `scripts_start_among_the_signals`). `DescendantRemoving`/`DescendantAdded`
/// fire only on ancestors the instance actually leaves or joins; an
/// ancestor of both the old and new parent sees neither.
///
/// A Tool a character comes to hold fires `Equipped` after its
/// `AncestryChanged`, and one it stops holding `Unequipped` before.
///
/// A script starts right after its own `AncestryChanged`, and before the
/// `Changed` of the `Disabled` that enabled it (same test).
pub(crate) fn expand<H: Clone>(
    change: &Change,
    starts: &[InstanceId],
    signals: &Signals<H>,
    collections: &Collections,
    dom: &Dom,
    gripless: &rustc_hash::FxHashSet<InstanceId>,
) -> Vec<Step> {
    let mut lighting = Vec::new();
    lighting_changed(change, signals, dom, &mut lighting);
    item_changed(change, signals, dom, &mut lighting);
    let mut steps = Steps {
        signals,
        collections,
        out: lighting.into_iter().map(Step::Fire).collect(),
    };
    let team = matches!(change, Change::Property { property, .. }
        if dom.database().property(*property).name == "Team");
    if team {
        team_changed(change, dom, &mut steps);
    }
    match change {
        Change::Created(_)
        | Change::Destroyed(_)
        | Change::Collected(_)
        | Change::TagAdded { .. }
        | Change::TagRemoved { .. }
        // Voxel edits fire nothing: `SmoothGrid` isn't scriptable.
        | Change::Voxels { .. } => {}
        Change::Removing {
            ancestors,
            descendant,
        } => {
            for &ancestor in ancestors {
                steps.fire(
                    ancestor,
                    SignalKind::Event("DescendantRemoving"),
                    FireArgs::Instance(*descendant),
                );
            }
        }
        // Most changed instances have no connections at all: one lookup
        // instead of one per signal.
        Change::Property { id, .. } | Change::Attribute { id, .. }
            if starts.is_empty() && !signals.instance_has_connections(*id) => {}
        Change::Property { id, property } if (crate::runtime::area::current().holds_pins)(dom, *id, *property) => {}
        Change::Property { property, .. } if holds_geometry(dom, *property) => {}
        Change::Property { id, property } if poses_silently(dom, *id, *property) => {}
        Change::Property { id, property } => {
            steps.start(starts);
            if (crate::runtime::area::current().resets_pins)(dom, *id, *property) {
                steps.fire(
                    *id,
                    SignalKind::Event("InputPinsChanged"),
                    FireArgs::None,
                );
            }
            // A view that changes with the property reports first
            // (Inference: Studio's order not isolated).
            let view = crate::api::properties::changes_with(dom, *id, *property);
            for p in view.into_iter().chain([*property]) {
                steps.fire(*id, SignalKind::Event("Changed"), FireArgs::Property(p));
                steps.fire(*id, SignalKind::Property(p), FireArgs::None);
            }
            steps.fire(
                *id,
                SignalKind::Event("HealthChanged"),
                FireArgs::Health(*property),
            );
        }
        Change::Attribute { id, name } => {
            steps.fire(
                *id,
                SignalKind::Event("AttributeChanged"),
                FireArgs::Attribute(name.clone()),
            );
            steps.fire(*id, SignalKind::Attribute(name.clone()), FireArgs::None);
        }
        Change::TagPresence { id, tag, present } => steps.fire(
            dom.root(),
            SignalKind::Tag {
                tag: tag.clone(),
                added: *present,
            },
            FireArgs::Instance(*id),
        ),
        Change::Destroying(id) => {
            steps.fire(*id, SignalKind::Event("Destroying"), FireArgs::None);
        }
        Change::Reparented {
            id,
            old_parent,
            new_parent,
            old_ancestors,
            new_ancestors,
            subtree,
            subtree_post_order,
        } => {
            if let Some(p) = old_parent {
                steps.fire(
                    *p,
                    SignalKind::Event("ChildRemoved"),
                    FireArgs::Instance(*id),
                );
            }
            let held = |parent: &Option<InstanceId>| {
                !gripless.contains(id)
                    && parent.is_some_and(|p| (crate::runtime::area::current().hears_hold)(dom, *id, p))
            };
            let workspace = dom.find_service("Workspace");
            let in_world = |ancestors: &[InstanceId]| {
                workspace.is_some_and(|workspace| ancestors.contains(&workspace))
            };
            let (left_world, joined_world) = (in_world(old_ancestors), in_world(new_ancestors));
            let (was_held, now_held) = (held(old_parent), held(new_parent));
            if was_held && !now_held {
                local_tool(dom, &mut steps, *id, *old_parent, "LocalToolUnequipped");
                steps.fire(*id, SignalKind::Event("Unequipped"), FireArgs::None);
            }
            for &ancestor in new_ancestors.iter().filter(|a| !old_ancestors.contains(a)) {
                // One look per ancestor, not one per instance moved.
                if !steps.heard(&SignalKey::event(ancestor, "DescendantAdded")) {
                    continue;
                }
                for &d in subtree {
                    steps.fire(
                        ancestor,
                        SignalKind::Event("DescendantAdded"),
                        FireArgs::Instance(d),
                    );
                }
            }
            if let Some(p) = new_parent {
                steps.fire(*p, SignalKind::Event("ChildAdded"), FireArgs::Instance(*id));
            }
            legacy_items(dom, &mut steps, old_ancestors, new_ancestors, subtree);
            for &d in subtree_post_order {
                steps.fire(
                    d,
                    SignalKind::Event("AncestryChanged"),
                    FireArgs::Ancestry {
                        child: *id,
                        parent: *new_parent,
                    },
                );
                if starts.contains(&d) {
                    steps.start(&[d]);
                }
                if d != *id
                    && joined_world
                    && !left_world
                    && !gripless.contains(&d)
                    && dom
                        .parent(d)
                        .is_some_and(|p| (crate::runtime::area::current().hears_hold)(dom, d, p))
                {
                    local_tool(dom, &mut steps, d, dom.parent(d), "LocalToolEquipped");
                    steps.fire(d, SignalKind::Event("Equipped"), FireArgs::Mouse);
                }
            }
            if now_held && joined_world && !(was_held && left_world) {
                local_tool(dom, &mut steps, *id, *new_parent, "LocalToolEquipped");
                steps.fire(*id, SignalKind::Event("Equipped"), FireArgs::Mouse);
            }
        }
    }
    if !team {
        team_changed(change, dom, &mut steps);
    }
    steps.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rook_dom::Dom;

    #[test]
    fn move_expands_only_connected_signals() {
        let mut dom = Dom::new();
        let ws = dom.get_service("Workspace").unwrap();
        let model = dom.create_by_name("Model").unwrap();
        let part = dom.create_by_name("Part").unwrap();
        dom.set_parent(part, Some(model)).unwrap();

        let mut s: Signals<()> = Signals::default();
        s.connect(SignalKey::event(ws, "ChildAdded"), (), false);
        s.connect(SignalKey::event(dom.root(), "DescendantAdded"), (), false);
        s.connect(SignalKey::event(part, "AncestryChanged"), (), false);

        let start = dom.journal().end();
        dom.set_parent(model, Some(ws)).unwrap();
        let steps: Vec<Step> = dom
            .journal()
            .since(start)
            .iter()
            .flat_map(|c| {
                expand(
                    c,
                    &[],
                    &s,
                    &Collections::default(),
                    &dom,
                    &Default::default(),
                )
            })
            .collect();
        assert_eq!(
            steps
                .iter()
                .map(|step| match step {
                    Step::Fire(firing) => &firing.args,
                    Step::Start(id) => panic!("{id:?} is no script"),
                })
                .collect::<Vec<_>>(),
            [
                &FireArgs::Instance(model),
                &FireArgs::Instance(part),
                &FireArgs::Instance(model),
                &FireArgs::Ancestry {
                    child: model,
                    parent: Some(ws)
                },
            ]
        );
    }
}
