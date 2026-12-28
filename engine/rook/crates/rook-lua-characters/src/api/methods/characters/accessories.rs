//! Accessories on characters: `Humanoid:AddAccessory`, `GetAccessories`
//! and `RemoveAccessories`, and the weld that holds a hat, hair or any
//! rigid accessory on (docs/behavior/characters/looks.md#accessories).

use mlua::Lua;
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{CFrame, Value};

use crate::api::methods::{mutate, ret_instances};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

/// The weld's name (Observed in Roblox characters; the creator-docs page
/// says only that it's a Weld).
const WELD: &str = "AccessoryWeld";

const RIGID: &str = "AccessoryRigidConstraint";

const HEAD_WELD: &str = "HeadWeld";

/// An accessory's Handle: its child part named so (creator-docs
/// Accoutrement).
pub(super) fn handle(dom: &Dom, accessory: InstanceId) -> Option<InstanceId> {
    dom.find_first_child(accessory, "Handle", false)
        .filter(|&h| dom.is_a(h, "BasePart"))
}

pub(super) fn weld(dom: &Dom, handle: InstanceId) -> Option<InstanceId> {
    dom.find_first_child(handle, WELD, false)
        .or_else(|| dom.find_first_child(handle, RIGID, false))
}

fn wearer_head(dom: &Dom, accessory: InstanceId) -> Option<InstanceId> {
    let model = dom.parent(accessory)?;
    dom.find_first_child_of_class(model, "Humanoid")?;
    dom.find_first_child(model, "Head", false)
        .filter(|&head| dom.is_a(head, "BasePart"))
}

pub(crate) fn head_weld(dom: &Dom, accessory: InstanceId) -> Option<InstanceId> {
    if !dom.is_a(accessory, "Accoutrement") {
        return None;
    }
    let handle = handle(dom, accessory)?;
    let head = wearer_head(dom, accessory)?;
    dom.children(head)
        .iter()
        .copied()
        .find(|&w| dom.name(w) == HEAD_WELD && dom.ref_property(w, "Part1") == Some(handle))
}

pub(crate) fn weld_loose(dom: &mut Dom, moved: InstanceId) -> Result<(), DomError> {
    let Some(workspace) = dom.find_service("Workspace") else {
        return Ok(());
    };
    if !dom.ancestors(moved).any(|up| up == workspace) {
        return Ok(());
    }
    let mut found = dom.descendants(moved);
    found.push(moved);
    for accessory in found {
        if !dom.is_a(accessory, "Accoutrement") || head_weld(dom, accessory).is_some() {
            continue;
        }
        let Some(handle) = handle(dom, accessory) else {
            continue;
        };
        let Some(head) = wearer_head(dom, accessory) else {
            continue;
        };
        if weld(dom, handle).is_some() {
            continue;
        }
        if dom
            .find_first_child_of_class(handle, "Attachment")
            .is_some()
        {
            if let Some(character) = dom.parent(accessory)
                && upgraded(dom, character)
                && (moved == accessory
                    || ["HumanoidRootPart", "UpperTorso"].iter().any(|name| {
                        dom.find_first_child(character, name, false)
                            .is_some_and(|part| dom.is_a(part, "BasePart"))
                    }))
                && matching_attachments(dom, character, handle).is_some()
            {
                attach(dom, character, accessory)?;
            }
            continue;
        }
        let joint = dom.create_by_name("Weld")?;
        dom.set_name(joint, HEAD_WELD.to_owned())?;
        dom.set_property_by_name(joint, "Part0", Value::Ref(Some(head.to_ref())))?;
        dom.set_property_by_name(joint, "Part1", Value::Ref(Some(handle.to_ref())))?;
        let c0 = CFrame::from_position(glam::Vec3::Y * 0.5);
        dom.set_property_by_name(joint, "C0", Value::CFrame(c0))?;
        dom.set_parent(joint, Some(head))?;
    }
    Ok(())
}

/// The character's attachment named `name` on one of its own parts: not
/// one inside an accessory, which would weld accessories to each other.
fn body_attachment(dom: &Dom, character: InstanceId, name: &str) -> Option<InstanceId> {
    dom.descendants(character).into_iter().find(|&a| {
        dom.is_a(a, "Attachment")
            && dom.name(a) == name
            && dom.parent(a).is_some_and(|p| dom.is_a(p, "BasePart"))
            && !dom
                .ancestors(a)
                .take_while(|&up| up != character)
                .any(|up| dom.is_a(up, "Accoutrement"))
    })
}

fn matching_attachments(
    dom: &Dom,
    character: InstanceId,
    handle: InstanceId,
) -> Option<(InstanceId, InstanceId)> {
    dom.children(handle)
        .iter()
        .filter(|&&a| dom.is_a(a, "Attachment"))
        .find_map(|&a| Some((a, body_attachment(dom, character, dom.name(a))?)))
}

fn upgraded(dom: &Dom, character: InstanceId) -> bool {
    dom.find_first_child_of_class(character, "Humanoid")
        .is_some_and(|humanoid| super::body::upgraded_r15(dom, humanoid))
}

/// Parent `accessory` to `character` and weld its Handle to the part
/// holding the character's attachment named like one of the Handle's, so
/// the two attachments meet (Confirmed: creator-docs
/// Humanoid:AddAccessory). Returns whether it was attached; with no match
/// it stays parented and loose, as Roblox leaves it.
///
/// The weld is a child of the Handle (Confirmed: creator-docs Accessory),
/// Part0 the Handle with its attachment's frame as C0, Part1 the body part
/// with its own as C1 (Inference: the frames that make the attachments
/// meet). The Handle moves there at once, before physics sees the weld.
pub(crate) fn attach(
    dom: &mut Dom,
    character: InstanceId,
    accessory: InstanceId,
) -> Result<bool, DomError> {
    dom.set_parent(accessory, Some(character))?;
    let Some(handle) = handle(dom, accessory) else {
        return Ok(false);
    };
    let Some((own, theirs)) = matching_attachments(dom, character, handle) else {
        weld_loose(dom, accessory)?;
        return Ok(false);
    };
    let Some(part) = dom.parent(theirs) else {
        return Ok(false);
    };
    if let Some(humanoid) = dom.find_first_child_of_class(character, "Humanoid") {
        super::appearance::fit_accessory(dom, humanoid, handle, part)?;
    }
    let c0 = dom
        .cframe_property(own, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    let c1 = dom
        .cframe_property(theirs, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    if let Some(at) = dom.cframe_property(part, "CFrame") {
        let placed = (at * c1 * c0.inverse()).rigid();
        dom.set_property_by_name(handle, "CFrame", Value::CFrame(placed))?;
    }
    if let Some(old) = weld(dom, handle) {
        dom.destroy(old)?;
    }
    if upgraded(dom, character) {
        let joint = dom.create_by_name("RigidConstraint")?;
        dom.set_name(joint, RIGID.to_owned())?;
        dom.set_property_by_name(joint, "Attachment0", Value::Ref(Some(own.to_ref())))?;
        dom.set_property_by_name(joint, "Attachment1", Value::Ref(Some(theirs.to_ref())))?;
        dom.set_parent(joint, Some(handle))?;
        return Ok(true);
    }
    let weld = dom.create_by_name("Weld")?;
    dom.set_name(weld, WELD.to_owned())?;
    dom.set_property_by_name(weld, "Part0", Value::Ref(Some(handle.to_ref())))?;
    dom.set_property_by_name(weld, "Part1", Value::Ref(Some(part.to_ref())))?;
    dom.set_property_by_name(weld, "C0", Value::CFrame(c0))?;
    dom.set_property_by_name(weld, "C1", Value::CFrame(c1))?;
    dom.set_parent(weld, Some(handle))?;
    Ok(true)
}

/// The character's accessories: its children that are Accessories
/// (creator-docs Humanoid:GetAccessories).
pub(crate) fn worn(dom: &Dom, character: InstanceId) -> Vec<InstanceId> {
    dom.children(character)
        .iter()
        .copied()
        .filter(|&c| dom.is_a(c, "Accessory"))
        .collect()
}

/// `Humanoid:AddAccessory(accessory)`.
pub(super) fn add_accessory(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if crate::runtime::ctx::args::is_bare_userdata(a.get(0)) {
        return Err(ScriptError(
            "AddAccessory should be passed a valid Accessory object.".into(),
        ));
    }
    let accessory = a.instance(0)?;
    mutate(lua, |w| match w.dom.parent(this) {
        Some(character)
            if upgraded(&w.dom, character) && !w.dom.is_ancestor_of(w.dom.root(), character) =>
        {
            w.dom.set_parent(accessory, Some(character))
        }
        Some(character) => attach(&mut w.dom, character, accessory).map(drop),
        None => Ok(()),
    })?;
    Outcome::ret(lua, ())
}

/// `Humanoid:GetAccessories()`.
pub(super) fn get_accessories(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let found = with_world(lua, |w| {
        w.dom
            .parent(this)
            .map(|c| worn(&w.dom, c))
            .unwrap_or_default()
    });
    ret_instances(lua, &found)
}

/// `Humanoid:RemoveAccessories()`: each is destroyed (creator-docs).
pub(super) fn remove_accessories(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let found = with_world(lua, |w| {
        w.dom
            .parent(this)
            .map(|c| worn(&w.dom, c))
            .unwrap_or_default()
    });
    for accessory in found {
        crate::runtime::removal::destroy(lua, accessory)?;
    }
    Outcome::ret(lua, ())
}
