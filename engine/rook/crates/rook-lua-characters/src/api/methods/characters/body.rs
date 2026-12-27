//! R6 and R15 part identity, replacement and attachment-based assembly.

mod upgrade;

use mlua::Lua;
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::Value;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{ApiResult, Args, Outcome, ScriptError, appearance, mutate, with_world};
use crate::runtime::world::World;
use crate::types::enums::{item_name, named_item};

/// The same six groups as BodyColors. The first name is R6's, the
/// remainder are R15's. Head is shared by both.
pub(super) fn limb_name(dom: &Dom, part: InstanceId) -> &'static str {
    if dom.is_a(part, "BasePart") {
        for (names, limb) in appearance::PAINTED.iter().zip([
            "Head", "Torso", "LeftArm", "RightArm", "LeftLeg", "RightLeg",
        ]) {
            if names.contains(&dom.name(part)) {
                return limb;
            }
        }
    }
    "Unknown"
}

pub(super) fn upgraded_r15(dom: &Dom, humanoid: InstanceId) -> bool {
    upgrade::of(dom, humanoid) == Some(upgrade::Upgrade::R15)
}

pub(super) fn accessory_handles(dom: &Dom, model: InstanceId) -> Vec<InstanceId> {
    dom.children(model)
        .iter()
        .filter(|&&child| dom.is_a(child, "Accoutrement"))
        .filter_map(|&child| dom.find_first_child(child, "Handle", false))
        .filter(|&handle| dom.is_a(handle, "BasePart"))
        .collect()
}

fn same_parent(dom: &Dom, h: InstanceId, part: InstanceId) -> bool {
    dom.parent(h).is_some() && dom.parent(h) == dom.parent(part)
}

fn queried_part(a: &Args, method: &str) -> ApiResult<InstanceId> {
    a.object(0)?
        .ok_or_else(|| ScriptError(format!("{method} must be passed a non-nil part.")))
}

pub(super) fn limb(lua: &Lua, h: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let part = queried_part(a, "GetLimb")?;
    let name = with_world(lua, |w| {
        let dom = &w.dom;
        same_parent(dom, h, part).then(|| limb_name(dom, part))
    })
    .ok_or_else(|| {
        ScriptError(
            "Humanoid:GetLimb() requires the part and Humanoid to have the same parent".into(),
        )
    })?;
    Outcome::ret(lua, named_item(lua, "Limb", name)?)
}

pub(super) fn body_part(lua: &Lua, h: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let part = queried_part(a, "GetBodyPartR15")?;
    let name = with_world(lua, |w| {
        let dom = &w.dom;
        same_parent(dom, h, part).then(|| {
            if !dom.is_a(part, "BasePart") {
                return "Unknown";
            }
            match dom.name(part) {
                "Head" => "Head",
                "UpperTorso" => "UpperTorso",
                "LowerTorso" => "LowerTorso",
                "LeftFoot" => "LeftFoot",
                "LeftLowerLeg" => "LeftLowerLeg",
                "LeftUpperLeg" => "LeftUpperLeg",
                "RightFoot" => "RightFoot",
                "RightLowerLeg" => "RightLowerLeg",
                "RightUpperLeg" => "RightUpperLeg",
                "LeftHand" => "LeftHand",
                "LeftLowerArm" => "LeftLowerArm",
                "LeftUpperArm" => "LeftUpperArm",
                "RightHand" => "RightHand",
                "RightLowerArm" => "RightLowerArm",
                "RightUpperArm" => "RightUpperArm",
                "HumanoidRootPart" => "RootPart",
                _ => "Unknown",
            }
        })
    })
    .ok_or_else(|| {
        ScriptError(
            "Humanoid:GetBodyPartR15() requires the part and Humanoid to have the same parent"
                .into(),
        )
    })?;
    Outcome::ret(lua, named_item(lua, "BodyPartR15", name)?)
}

pub(super) fn replace(lua: &Lua, h: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let item =
        item_name(lua, a.get(0), "BodyPartR15").ok_or_else(|| a.cast_error(0, "BodyPartR15"))?;
    let replacement = a
        .object(1)?
        .filter(|&part| with_world(lua, |w| w.dom.is_a(part, "BasePart")))
        .ok_or_else(|| {
            ScriptError("ReplaceBodyPartR15 must be passed a non-nil BasePart.".into())
        })?;
    let name = if item == "RootPart" {
        "HumanoidRootPart"
    } else {
        item
    };
    let replaced = mutate(lua, |w| {
        let dom = &mut w.dom;
        let Some(model) = dom.parent(h).filter(|&m| dom.is_a(m, "Model")) else {
            return Ok(false);
        };
        if item == "Unknown"
            || dom.enum_item_property(h, "RigType") != Some("R15")
            || dom.is_destroyed(replacement)
            || !matches!(dom.check_parent(replacement, Some(model)), Ok(true))
        {
            return Ok(false);
        }
        let Some(old) = dom
            .children(model)
            .iter()
            .copied()
            .find(|&id| dom.is_a(id, "BasePart") && dom.name(id) == name)
        else {
            return Ok(false);
        };
        if dom.is_ancestor_of(replacement, old) || dom.is_ancestor_of(old, replacement) {
            return Ok(false);
        }
        let primary = dom.ref_property(model, "PrimaryPart") == Some(old);
        if let Some(collides) = dom.bool_property(old, "CanCollide") {
            dom.set_property_by_name(replacement, "CanCollide", Value::Bool(collides))?;
        }
        let jointed = !upgrade::animation_joints(dom, model).is_empty();
        let motor = dom.children(old).iter().any(|&c| dom.is_a(c, "Motor6D"));
        dom.set_parent(replacement, Some(model))?;
        if primary {
            dom.set_property_by_name(model, "PrimaryPart", Value::Ref(Some(replacement.to_ref())))?;
        }
        dom.destroy(old)?;
        if has_rig_attachment(dom, replacement)
            && let Some(root) = super::humanoid_root(dom, h)
        {
            appearance::fit_replacement(dom, model, replacement)?;
            let upgrade = upgrade::of(dom, h).filter(|_| jointed);
            let before = upgrade::animation_joints(dom, model);
            assemble(dom, model, h, root, upgrade.is_some() && !motor)?;
            if let Some(upgrade) = upgrade {
                upgrade::sockets(w, model, &before)?;
                upgrade::no_collisions(&mut w.dom, model, upgrade)?;
            }
        }
        Ok(true)
    })?;
    Outcome::ret(lua, replaced)
}

pub(super) fn build_rig(lua: &Lua, h: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let (model, root) = with_world(lua, |w| {
        w.dom.parent(h).zip(super::humanoid_root(&w.dom, h))
    })
    .ok_or_else(|| ScriptError("Humanoid has no HumanoidRootPart.".into()))?;
    mutate(lua, |w| {
        let Some(upgrade) = upgrade::of(&w.dom, h) else {
            return assemble(&mut w.dom, model, h, root, false);
        };
        let before = upgrade::animation_joints(&w.dom, model);
        assemble(&mut w.dom, model, h, root, upgrade == upgrade::Upgrade::R15)?;
        upgrade::sockets(w, model, &before)?;
        upgrade::no_collisions(&mut w.dom, model, upgrade)
    })?;
    Outcome::ret(lua, ())
}

pub(super) fn upgrade_generated(w: &mut World, model: InstanceId) -> Result<(), DomError> {
    let Some(h) = w.dom.find_first_child_of_class(model, "Humanoid") else {
        return Ok(());
    };
    if upgrade::of(&w.dom, h) != Some(upgrade::Upgrade::R15) {
        return Ok(());
    }
    let Some(root) = super::humanoid_root(&w.dom, h) else {
        return Ok(());
    };
    let dom = &mut w.dom;
    let mut motors = dom.descendants(model);
    motors.retain(|&joint| {
        dom.class_name(joint) == "Motor6D" && {
            let attachment = format!("{}RigAttachment", dom.name(joint));
            ["Part0", "Part1"].into_iter().all(|end| {
                dom.ref_property(joint, end)
                    .is_some_and(|p| dom.find_first_child(p, &attachment, false).is_some())
            })
        }
    });
    for motor in motors {
        dom.destroy(motor)?;
    }
    let before = upgrade::animation_joints(dom, model);
    assemble(dom, model, h, root, true)?;
    upgrade::sockets(w, model, &before)?;
    upgrade::no_collisions(&mut w.dom, model, upgrade::Upgrade::R15)
}

fn has_rig_attachment(dom: &Dom, part: InstanceId) -> bool {
    dom.children(part)
        .iter()
        .any(|&a| dom.is_a(a, "Attachment") && dom.name(a).ends_with("RigAttachment"))
}

/// Visit each connected part once. Duplicate names cannot introduce
/// cycles, and detached islands don't become part of this rig.
fn assemble(
    dom: &mut Dom,
    model: InstanceId,
    h: InstanceId,
    root: InstanceId,
    upgraded: bool,
) -> Result<(), DomError> {
    appearance::prepare_rig(dom, model, h)?;
    let mut pairs: FxHashMap<String, Vec<(InstanceId, InstanceId)>> = FxHashMap::default();
    for part in dom
        .descendants(model)
        .into_iter()
        .filter(|&p| dom.is_a(p, "BasePart"))
    {
        for &a in dom.children(part) {
            if dom.is_a(a, "Attachment")
                && let Some(name) = dom.name(a).strip_suffix("RigAttachment")
            {
                pairs.entry(name.to_owned()).or_default().push((part, a));
            }
        }
    }
    let mut visited = FxHashSet::default();
    visited.insert(root);
    let mut work = vec![root];
    while let Some(part) = work.pop() {
        for a in dom.children(part).to_vec() {
            if !dom.is_a(a, "Attachment") {
                continue;
            }
            let Some(name) = dom.name(a).strip_suffix("RigAttachment") else {
                continue;
            };
            let Some((&(other, b), name)) =
                pairs.get_key_value(name).and_then(|(name, matches)| {
                    matches
                        .iter()
                        .find(|(p, _)| !visited.contains(p))
                        .map(|pair| (pair, name))
                })
            else {
                continue;
            };
            connect(dom, name, part, a, other, b, upgraded)?;
            visited.insert(other);
            work.push(other);
        }
    }
    appearance::refit(dom, model)
}

fn connect(
    dom: &mut Dom,
    name: &str,
    part: InstanceId,
    a: InstanceId,
    other: InstanceId,
    b: InstanceId,
    upgraded: bool,
) -> Result<(), DomError> {
    let old = [other, part]
        .into_iter()
        .flat_map(|p| dom.children(p))
        .copied()
        .find(|&j| {
            dom.name(j) == name && (dom.is_a(j, "Motor6D") || dom.is_a(j, "AnimationConstraint"))
        });
    if let Some(held) = old.filter(|&j| dom.is_a(j, "AnimationConstraint")) {
        for (end, at) in [("Attachment0", a), ("Attachment1", b)] {
            dom.set_property_by_name(held, end, Value::Ref(Some(at.to_ref())))?;
        }
        return Ok(());
    }
    if upgraded && old.is_none() {
        return upgrade::animation_joint(dom, name, a, b, other);
    }
    let joint = match old {
        Some(j) => j,
        None => {
            let j = dom.create_by_name("Motor6D")?;
            dom.set_name(j, name.to_owned())?;
            j
        }
    };
    for (end, frame, p, attachment) in [("Part0", "C0", part, a), ("Part1", "C1", other, b)] {
        dom.set_property_by_name(joint, end, Value::Ref(Some(p.to_ref())))?;
        if let Some(cf) = dom.cframe_property(attachment, "CFrame") {
            dom.set_property_by_name(joint, frame, Value::CFrame(cf))?;
        }
    }
    if old.is_none() {
        dom.set_parent(joint, Some(other))?;
    }
    Ok(())
}
