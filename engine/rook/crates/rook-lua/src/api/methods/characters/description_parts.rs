//! Descriptions nested in an applied HumanoidDescription: AccessoryDescription
//! and MakeupDescription put instances on the character and answer
//! `GetAppliedInstance` with the instance they put on
//! (docs/behavior/characters/looks.md#descriptions).

use rustc_hash::FxHashMap;

use mlua::Lua;
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::Value;

use super::accessories;
use crate::api::methods::ret_instance;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

struct Worn {
    source: InstanceId,
    kind: Option<u32>,
    instance: InstanceId,
}

pub(super) fn replace_applied(
    dom: &mut Dom,
    applied: &mut FxHashMap<InstanceId, InstanceId>,
    humanoid: InstanceId,
    character: InstanceId,
    description: InstanceId,
    reuse: bool,
) -> Result<(), DomError> {
    let mut worn = Vec::new();
    if let Some(old) = dom.find_first_child_of_class(humanoid, "HumanoidDescription") {
        worn = take_worn(dom, applied, old, character, reuse)?;
        dom.set_parent(old, None)?;
    }
    if let Some(copy) = dom.clone_instance(description) {
        dom.set_parent(copy, Some(humanoid))?;
        applied.extend(apply_children(dom, copy, character, &mut worn)?);
    }
    for left in worn {
        dom.destroy(left.instance)?;
    }
    Ok(())
}

fn take_worn(
    dom: &mut Dom,
    applied: &mut FxHashMap<InstanceId, InstanceId>,
    description: InstanceId,
    character: InstanceId,
    reuse: bool,
) -> Result<Vec<Worn>, DomError> {
    let mut worn = Vec::new();
    for child in dom.children(description).to_vec() {
        let Some(instance) = applied.remove(&child) else {
            continue;
        };
        if dom.is_destroyed(instance) {
            continue;
        }
        let source = (reuse && dom.class_name(child) == "AccessoryDescription")
            .then(|| dom.ref_property(child, "Instance"))
            .flatten();
        match source {
            Some(source) if dom.parent(instance) == Some(character) => worn.push(Worn {
                source,
                kind: dom.enum_property(child, "AccessoryType"),
                instance,
            }),
            _ => dom.destroy(instance)?,
        }
    }
    Ok(worn)
}

/// Put the nested descriptions of an applied description copy onto
/// `character`, returning the applied instance description child to put
/// on the character.
fn apply_children(
    dom: &mut Dom,
    description: InstanceId,
    character: InstanceId,
    worn: &mut Vec<Worn>,
) -> Result<Vec<(InstanceId, InstanceId)>, DomError> {
    let mut applied = Vec::new();
    let mut makeup = Vec::new();
    for child in dom.children(description).to_vec() {
        match dom.class_name(child) {
            "AccessoryDescription" => {
                if let Some(instance) = apply_accessory(dom, child, character, worn)? {
                    applied.push((child, instance));
                }
            }
            "MakeupDescription" if draws(dom, child) => makeup.push(child),
            "MakeupDescription" => dom.destroy(child)?,
            _ => {}
        }
    }
    if let Some((decal, children)) = apply_makeup(dom, character, &makeup)? {
        for child in children {
            applied.push((child, decal));
        }
    }
    Ok(applied)
}

fn draws(dom: &Dom, layer: InstanceId) -> bool {
    super::worn::id_property(dom, layer, "AssetId") > 0
        || dom
            .ref_property(layer, "Instance")
            .and_then(|source| find_decal(dom, source))
            .is_some_and(|decal| {
                ["TextureContent", "ColorMapContent"]
                    .iter()
                    .any(|name| has_image(dom, decal, name))
            })
}

fn has_image(dom: &Dom, decal: InstanceId, name: &str) -> bool {
    dom.content_object_property(decal, name).is_some()
        || dom
            .content_property(decal, name)
            .is_some_and(|url| !url.trim().is_empty())
}

fn apply_accessory(
    dom: &mut Dom,
    child: InstanceId,
    character: InstanceId,
    worn: &mut Vec<Worn>,
) -> Result<Option<InstanceId>, DomError> {
    let Some(source) = dom.ref_property(child, "Instance") else {
        return Ok(None);
    };
    let kind = dom.enum_property(child, "AccessoryType");
    let kept = worn
        .iter()
        .position(|w| w.source == source && w.kind == kind)
        .map(|i| worn.remove(i).instance);
    if let Some(kept) = kept {
        dom.set_property_by_name(child, "IsLayered", Value::Bool(is_layered(dom, kept)))?;
        return Ok(Some(kept));
    }
    let Some(source) = find_accessory(dom, source) else {
        return Ok(None);
    };
    let Some(copy) = dom.clone_instance(source) else {
        return Ok(None);
    };
    if let Some(kind) = kind {
        dom.set_property_by_name(copy, "AccessoryType", Value::Enum(kind))?;
    }
    dom.set_property_by_name(child, "IsLayered", Value::Bool(is_layered(dom, copy)))?;
    accessories::attach(dom, character, copy)?;
    Ok(Some(copy))
}

fn is_layered(dom: &Dom, accessory: InstanceId) -> bool {
    dom.descendants(accessory)
        .into_iter()
        .any(|d| dom.is_a(d, "WrapLayer"))
}

/// MakeupDescription children are composed into one optional Decal under
/// the character's Head. Rook has no compositor, so the Decal is a clone
/// of the highest-ordered layer's Decal (or a new blank Decal for an
/// AssetId-only description), shared by all its MakeupDescription children
/// (Approximation).
fn apply_makeup(
    dom: &mut Dom,
    character: InstanceId,
    children: &[InstanceId],
) -> Result<Option<(InstanceId, Vec<InstanceId>)>, DomError> {
    if children.is_empty() {
        return Ok(None);
    }
    let mut layers: Vec<(f64, i64, InstanceId, Option<InstanceId>)> = children
        .iter()
        .map(|&child| {
            let order = dom.number_property(child, "Order").unwrap_or(0.0);
            let asset = super::worn::id_property(dom, child, "AssetId");
            let decal = dom
                .ref_property(child, "Instance")
                .and_then(|source| find_decal(dom, source));
            (order, asset, child, decal)
        })
        .collect();
    let Some(head) = dom
        .find_first_child(character, "Head", false)
        .filter(|&h| dom.is_a(h, "BasePart") || dom.is_a(h, "MeshPart"))
    else {
        return Ok(None);
    };
    layers.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    let source = layers.iter().rev().find_map(|&(_, _, _, decal)| decal);
    let decal = match source.and_then(|d| dom.clone_instance(d)) {
        Some(copy) => copy,
        None => {
            let decal = dom.create_by_name("Decal")?;
            dom.set_name(decal, "Makeup".into())?;
            decal
        }
    };
    dom.set_parent(decal, Some(head))?;
    Ok(Some((decal, children.to_vec())))
}

fn find_decal(dom: &Dom, source: InstanceId) -> Option<InstanceId> {
    if dom.is_destroyed(source) {
        return None;
    }
    if dom.is_a(source, "Decal") {
        return Some(source);
    }
    dom.descendants(source)
        .into_iter()
        .find(|&d| dom.is_a(d, "Decal"))
}

/// The Accessory to copy for an AccessoryDescription's `Instance`: the
/// instance itself, or one inside it.
fn find_accessory(dom: &Dom, source: InstanceId) -> Option<InstanceId> {
    if dom.is_destroyed(source) {
        return None;
    }
    if dom.is_a(source, "Accessory") {
        return Some(source);
    }
    dom.descendants(source)
        .into_iter()
        .find(|&d| dom.is_a(d, "Accessory"))
}

/// The applied instance an `AccessoryDescription` or `MakeupDescription`
/// child of the applied description put on the character.
pub(super) fn get_applied_instance(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let class = with_world(lua, |w| w.dom.class_name(this).to_owned());
    let found = with_world(lua, |w| -> Result<Option<InstanceId>, ScriptError> {
        let dom = &w.dom;
        let unparented = |child: &str, parent: &str| {
            ScriptError(format!(
                "{child} is not parented to a {parent}. Did you call ApplyDescription()?"
            ))
        };
        let description = dom
            .parent(this)
            .filter(|&p| dom.is_a(p, "HumanoidDescription"))
            .ok_or_else(|| unparented(&class, "HumanoidDescription"))?;
        let humanoid = dom
            .parent(description)
            .filter(|&p| dom.is_a(p, "Humanoid"))
            .ok_or_else(|| {
                let named = if class == "AccessoryDescription" {
                    "HumanoidDescription"
                } else {
                    &class
                };
                unparented(named, "Humanoid")
            })?;
        if dom.find_first_child_of_class(humanoid, "HumanoidDescription") != Some(description) {
            return Err(ScriptError(format!(
                "{class} is not a child of an applied HumanoidDescription"
            )));
        }
        let Some(instance) = w.looks.applied_children.get(&this).copied() else {
            return Err(ScriptError(format!(
                "No applied instance was found for this {class}"
            )));
        };
        if dom.is_destroyed(instance) || dom.parent(instance).is_none() {
            return Err(ScriptError(format!(
                "No applied instance was found for this {class}"
            )));
        }
        Ok(Some(instance))
    });
    match found {
        Ok(instance) => ret_instance(lua, instance),
        Err(e) => Err(e),
    }
}
