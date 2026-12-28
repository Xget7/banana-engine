//! Putting one loaded avatar asset on a character: an accessory, a piece
//! of classic clothing, a face, a head or a body part, each from the Model
//! its published asset loads as (docs/behavior/characters/looks.md).

use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{CFrame, Value};

use super::accessories;
use super::worn::{ACCESSORY_SLOTS, LAYERED_SLOTS, Slot};
use crate::api::properties::content_value;

/// What putting an asset on came to, for the one log line a miss gets.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PutOn {
    /// These instances are on the character now.
    Done(Vec<InstanceId>),
    /// The asset holds nothing this slot can use, or the character has
    /// nothing to put it on.
    Unusable,
}

/// Put `asset` (the loaded Model, left as it was) on `character` in
/// `slot`'s way.
pub(crate) fn put_on(
    dom: &mut Dom,
    character: InstanceId,
    slot: Slot,
    asset: InstanceId,
) -> Result<PutOn, DomError> {
    match slot {
        Slot::Accessory(i) => accessory(dom, character, asset, ACCESSORY_SLOTS[usize::from(i)].2),
        Slot::Layered(i) => accessory(dom, character, asset, LAYERED_SLOTS[usize::from(i)].1),
        Slot::SHIRT => clothing(dom, character, asset, "Shirt"),
        Slot::PANTS => clothing(dom, character, asset, "Pants"),
        Slot::GRAPHIC => clothing(dom, character, asset, "ShirtGraphic"),
        Slot::FACE => face(dom, character, asset),
        Slot::HEAD => head(dom, character, asset),
        Slot::Single(_) => body_parts(dom, character, asset),
    }
}

pub(super) fn take_off(
    dom: &mut Dom,
    character: InstanceId,
    slot: Slot,
    keep: Option<InstanceId>,
) -> Result<(), DomError> {
    let kind = match slot {
        Slot::Accessory(i) => Some(ACCESSORY_SLOTS[usize::from(i)].2),
        Slot::Layered(i) => Some(LAYERED_SLOTS[usize::from(i)].1),
        Slot::Single(_) => None,
    };
    let class = match slot {
        Slot::SHIRT => "Shirt",
        Slot::PANTS => "Pants",
        Slot::GRAPHIC => "ShirtGraphic",
        Slot::Accessory(_) | Slot::Layered(_) => "Accessory",
        Slot::Single(_) => return Ok(()),
    };
    for worn in dom.children(character).to_vec() {
        if keep != Some(worn)
            && dom.is_a(worn, class)
            && (kind.is_none() || dom.enum_item_property(worn, "AccessoryType") == kind)
        {
            dom.destroy(worn)?;
        }
    }
    Ok(())
}

/// The first instance of `class` among `asset`'s descendants.
fn find(dom: &Dom, asset: InstanceId, class: &str) -> Option<InstanceId> {
    dom.descendants(asset)
        .into_iter()
        .find(|&d| dom.is_a(d, class))
}

/// An accessory: a copy of the asset's Accessory, its `AccessoryType` set
/// from the slot (Confirmed: creator-docs Accessory.AccessoryType is set
/// when equipped by spawning or ApplyDescription), attached as
/// `Humanoid:AddAccessory` does. Its Handle stops colliding (Inference:
/// worn hats in Roblox don't catch on doorways).
fn accessory(
    dom: &mut Dom,
    character: InstanceId,
    asset: InstanceId,
    kind: &str,
) -> Result<PutOn, DomError> {
    let Some(copy) = find(dom, asset, "Accessory").and_then(|a| dom.clone_instance(a)) else {
        return Ok(PutOn::Unusable);
    };
    let item = rook_reflection::database()
        .enum_by_name("AccessoryType")
        .and_then(|e| e.item_value(kind));
    if let Some(item) = item {
        dom.set_property_by_name(copy, "AccessoryType", Value::Enum(item))?;
    }
    if let Some(handle) = dom.find_first_child(copy, "Handle", false)
        && dom.is_a(handle, "BasePart")
    {
        dom.set_property_by_name(handle, "CanCollide", Value::Bool(false))?;
    }
    accessories::attach(dom, character, copy)?;
    Ok(PutOn::Done(vec![copy]))
}

/// A Shirt, Pants or ShirtGraphic: a copy of the asset's, in place of the
/// character's own of that class (Confirmed: creator-docs
/// HumanoidDescription, one of each).
fn clothing(
    dom: &mut Dom,
    character: InstanceId,
    asset: InstanceId,
    class: &str,
) -> Result<PutOn, DomError> {
    let Some(copy) = find(dom, asset, class).and_then(|c| dom.clone_instance(c)) else {
        return Ok(PutOn::Unusable);
    };
    for old in dom.children(character).to_vec() {
        if dom.class_name(old) == class {
            dom.destroy(old)?;
        }
    }
    dom.set_parent(copy, Some(character))?;
    Ok(PutOn::Done(vec![copy]))
}

/// The head's face Decal, named `face` (Confirmed: creator-docs
/// HumanoidDescription.Face is drawn by a Decal named face in the Head).
fn face_decal(dom: &Dom, head: InstanceId) -> Option<InstanceId> {
    dom.children(head)
        .iter()
        .copied()
        .find(|&c| dom.is_a(c, "Decal") && dom.name(c).eq_ignore_ascii_case("face"))
}

/// A face: a copy of the asset's Decal in place of the head's face.
fn face(dom: &mut Dom, character: InstanceId, asset: InstanceId) -> Result<PutOn, DomError> {
    let Some(head) = dom.find_first_child(character, "Head", false) else {
        return Ok(PutOn::Unusable);
    };
    let Some(copy) = find(dom, asset, "Decal").and_then(|d| dom.clone_instance(d)) else {
        return Ok(PutOn::Unusable);
    };
    if let Some(old) = face_decal(dom, head) {
        dom.destroy(old)?;
    }
    dom.set_name(copy, "face".into())?;
    dom.set_property_by_name(copy, "Face", Value::Enum(5))?;
    dom.set_parent(copy, Some(head))?;
    Ok(PutOn::Done(vec![copy]))
}

/// A head. A MeshPart Head in the asset (R15 heads) replaces the body's
/// as body parts do. Else a SpecialMesh (classic and dynamic heads) gives
/// the head its mesh: an R6 head's SpecialMesh is replaced, an R15
/// MeshPart head takes its MeshId and TextureID, and the mesh's
/// Vector3Values named after the head's attachments move them
/// (Inference from the assets: a dynamic head's Model carries those
/// values beside its mesh). The face stays: a head whose texture draws
/// its own face is Roblox's dynamic head, out of Rook's scope.
fn head(dom: &mut Dom, character: InstanceId, asset: InstanceId) -> Result<PutOn, DomError> {
    if dom
        .descendants(asset)
        .into_iter()
        .any(|d| dom.name(d) == "Head" && dom.is_a(d, "BasePart"))
    {
        return body_parts(dom, character, asset);
    }
    let Some(head) = dom.find_first_child(character, "Head", false) else {
        return Ok(PutOn::Unusable);
    };
    let Some(mesh) = find(dom, asset, "SpecialMesh") else {
        return Ok(PutOn::Unusable);
    };
    if dom.is_a(head, "MeshPart") {
        let mesh_id = content(dom, mesh, &["MeshContent", "MeshId"]);
        let texture = content(dom, mesh, &["TextureContent", "TextureId"]);
        if mesh_id.is_empty() {
            return Ok(PutOn::Unusable);
        }
        dom.set_property_by_name(head, "MeshContent", content_value(&mesh_id))?;
        dom.set_property_by_name(head, "TextureContent", content_value(&texture))?;
        for value in dom.children(mesh).to_vec() {
            let Some(at) = dom
                .is_a(value, "Vector3Value")
                .then(|| dom.vector3_property(value, "Value"))
                .flatten()
            else {
                continue;
            };
            let name = dom.name(value).to_owned();
            if let Some(a) = dom.find_first_child(head, &name, false)
                && dom.is_a(a, "Attachment")
            {
                let mut cf = dom.cframe_property(a, "CFrame").unwrap_or(CFrame::IDENTITY);
                cf.position = at;
                dom.set_property_by_name(a, "CFrame", Value::CFrame(cf))?;
            }
        }
        return Ok(PutOn::Done(vec![head]));
    }
    let Some(copy) = dom.clone_instance(mesh) else {
        return Ok(PutOn::Unusable);
    };
    for old in dom.children(head).to_vec() {
        if dom.is_a(old, "DataModelMesh") {
            dom.destroy(old)?;
        }
    }
    dom.set_parent(copy, Some(head))?;
    Ok(PutOn::Done(vec![copy]))
}

/// The first of `names` that holds a URL, trimmed (asset files carry
/// stray spaces: Measured, user 1's Pants template ends in one).
fn content(dom: &Dom, id: InstanceId, names: &[&str]) -> String {
    names
        .iter()
        .find_map(|n| dom.content_property(id, n).filter(|u| !u.trim().is_empty()))
        .map(|u| u.trim().to_owned())
        .unwrap_or_default()
}

/// The folder of R15 parts a body part asset offers for `character`:
/// `R15ArtistIntent` when its Humanoid scales automatically, else
/// `R15Fixed` (Inference from the folder names: the artist's own shapes
/// where the game lets bodies keep their proportions), falling back to
/// whichever there is.
fn r15_folder(dom: &Dom, character: InstanceId, asset: InstanceId) -> Option<InstanceId> {
    let humanoid = dom.find_first_child_of_class(character, "Humanoid");
    let automatic = humanoid
        .and_then(|h| dom.bool_property(h, "AutomaticScalingEnabled"))
        .unwrap_or(true);
    let order = if automatic {
        ["R15ArtistIntent", "R15Fixed"]
    } else {
        ["R15Fixed", "R15ArtistIntent"]
    };
    order
        .into_iter()
        .find_map(|name| dom.find_first_child(asset, name, true))
}

/// Body parts. On an R15 body each part in the asset's R15 folder
/// replaces the body's part of its name; on an R6 body the asset's
/// CharacterMesh goes in the character (Confirmed: creator-docs
/// CharacterMesh is how R6 bodies wear packages).
fn body_parts(dom: &mut Dom, character: InstanceId, asset: InstanceId) -> Result<PutOn, DomError> {
    let r15 = dom
        .find_first_child_of_class(character, "Humanoid")
        .and_then(|h| dom.enum_item_property(h, "RigType"))
        == Some("R15");
    if !r15 {
        let Some(copy) = find(dom, asset, "CharacterMesh").and_then(|m| dom.clone_instance(m))
        else {
            return Ok(PutOn::Unusable);
        };
        dom.set_parent(copy, Some(character))?;
        return Ok(PutOn::Done(vec![copy]));
    }
    let folder = r15_folder(dom, character, asset);
    let parts: Vec<InstanceId> = match folder {
        Some(f) => dom.children(f).to_vec(),
        // A head asset may hold its MeshPart Head anywhere.
        None => dom.descendants(asset),
    };
    let mut done = Vec::new();
    for part in parts {
        if !dom.is_a(part, "BasePart") {
            continue;
        }
        let name = dom.name(part).to_owned();
        let Some(old) = dom
            .find_first_child(character, &name, false)
            .filter(|&p| dom.is_a(p, "BasePart"))
        else {
            continue;
        };
        if let Some(new) = dom.clone_instance(part) {
            replace_part(dom, character, old, new)?;
            done.push(new);
        }
    }
    if done.is_empty() {
        return Ok(PutOn::Unusable);
    }
    rejoin(dom, character)?;
    Ok(PutOn::Done(done))
}

/// What a replaced body part keeps of the old one: how it behaves in the
/// world and its color (Inference: Roblox's own new parts behave as the
/// rig's did and wear the body colors).
const KEPT: [&str; 7] = [
    "Color",
    "CanCollide",
    "CanQuery",
    "CanTouch",
    "Massless",
    "Anchored",
    "Transparency",
];

/// Put `new` where `old` is in `character`: it gets `old`'s place and
/// [`KEPT`] properties, scaled as the body is; `old`'s joints, Decals and
/// everything but its attachments and its values move to `new`, every
/// reference to `old` follows, and `old` goes.
pub(super) fn replace_part(
    dom: &mut Dom,
    character: InstanceId,
    old: InstanceId,
    new: InstanceId,
) -> Result<(), DomError> {
    let entered = dom
        .find_service("Workspace")
        .is_some_and(|workspace| dom.is_ancestor_of(workspace, character));
    for name in KEPT.iter().filter(|&&name| entered || name != "CanCollide") {
        #[expect(
            clippy::disallowed_methods,
            reason = "each kept property is copied as it is, whatever its type"
        )]
        if let Some(v) = dom.property_by_name(old, name) {
            dom.set_property_by_name(new, name, v)?;
        }
    }
    super::appearance::fit_replacement(dom, character, new)?;
    if let Some(at) = dom.cframe_property(old, "CFrame") {
        dom.set_property_by_name(new, "CFrame", Value::CFrame(at))?;
    }
    for child in dom.children(old).to_vec() {
        let keep = !dom.is_a(child, "Attachment")
            && !dom.is_a(child, "ValueBase")
            && !dom.is_a(child, "WrapTarget")
            && dom.find_first_child(new, dom.name(child), false).is_none();
        if keep {
            dom.set_parent(child, Some(new))?;
        }
    }
    dom.set_parent(new, Some(character))?;
    for joint in dom.descendants(character) {
        for end in ["Attachment0", "Attachment1"] {
            let Some(at) = dom.ref_property(joint, end) else {
                continue;
            };
            if dom.parent(at) == Some(old)
                && let Some(same) = dom.find_first_child(new, dom.name(at), false)
            {
                dom.set_property_by_name(joint, end, Value::Ref(Some(same.to_ref())))?;
            }
        }
        if !dom.is_a(joint, "JointInstance") {
            continue;
        }
        for end in ["Part0", "Part1"] {
            if dom.ref_property(joint, end) == Some(old) {
                dom.set_property_by_name(joint, end, Value::Ref(Some(new.to_ref())))?;
            }
        }
    }
    dom.destroy(old)
}

/// Set every Motor6D's frames from its two parts' attachments named after
/// it plus `RigAttachment` (Confirmed: creator-docs
/// Humanoid:BuildRigFromAttachments builds joints from such pairs), then
/// put the parts where the joints hold them and fit HipHeight to the new
/// legs.
pub(super) fn rejoin(dom: &mut Dom, character: InstanceId) -> Result<(), DomError> {
    for joint in dom.descendants(character) {
        if !dom.is_a(joint, "Motor6D") {
            continue;
        }
        let name = format!("{}RigAttachment", dom.name(joint));
        let frame = |end: &str| {
            let part = dom.ref_property(joint, end)?;
            let a = dom.find_first_child(part, &name, false)?;
            dom.cframe_property(a, "CFrame")
        };
        if let (Some(c0), Some(c1)) = (frame("Part0"), frame("Part1")) {
            dom.set_property_by_name(joint, "C0", Value::CFrame(c0))?;
            dom.set_property_by_name(joint, "C1", Value::CFrame(c1))?;
        }
    }
    super::appearance::refit(dom, character)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rook_types::Vector3;

    fn part(dom: &mut Dom, parent: InstanceId, class: &str, name: &str) -> InstanceId {
        let p = dom.create_by_name(class).unwrap();
        dom.set_name(p, name.into()).unwrap();
        dom.set_parent(p, Some(parent)).unwrap();
        p
    }

    fn attachment(dom: &mut Dom, parent: InstanceId, name: &str, y: f32) {
        let a = part(dom, parent, "Attachment", name);
        let cf = CFrame::from_position(glam::Vec3::new(0.0, y, 0.0));
        dom.set_property_by_name(a, "CFrame", Value::CFrame(cf))
            .unwrap();
    }

    /// A two-part R15-like body: a LowerTorso root and a LeftUpperLeg
    /// hung from it by LeftHip, and an asset whose R15ArtistIntent leg is
    /// longer, with its hip attachment higher up.
    fn body_and_leg() -> (Dom, InstanceId, InstanceId) {
        let mut dom = Dom::new();
        let character = dom.create_by_name("Model").unwrap();
        let humanoid = part(&mut dom, character, "Humanoid", "Humanoid");
        dom.set_property_by_name(humanoid, "RigType", Value::Enum(1))
            .unwrap();
        let root = part(&mut dom, character, "Part", "HumanoidRootPart");
        let leg = part(&mut dom, character, "MeshPart", "LeftUpperLeg");
        dom.set_property_by_name(
            leg,
            "Color",
            Value::Color3(rook_types::Color3::new(1.0, 0.0, 0.0)),
        )
        .unwrap();
        attachment(&mut dom, root, "LeftHipRigAttachment", -1.0);
        attachment(&mut dom, leg, "LeftHipRigAttachment", 0.5);
        let hip = part(&mut dom, leg, "Motor6D", "LeftHip");
        dom.set_property_by_name(hip, "Part0", Value::Ref(Some(root.to_ref())))
            .unwrap();
        dom.set_property_by_name(hip, "Part1", Value::Ref(Some(leg.to_ref())))
            .unwrap();

        let asset = dom.create_by_name("Model").unwrap();
        let folder = part(&mut dom, asset, "Folder", "R15ArtistIntent");
        let new = part(&mut dom, folder, "MeshPart", "LeftUpperLeg");
        dom.set_property_by_name(
            new,
            "Size",
            Value::Vector3(Vector3(glam::Vec3::new(1.0, 3.0, 1.0))),
        )
        .unwrap();
        attachment(&mut dom, new, "LeftHipRigAttachment", 1.25);
        let other = part(&mut dom, asset, "Folder", "R15Fixed");
        part(&mut dom, other, "MeshPart", "LeftUpperLeg");
        (dom, character, asset)
    }

    #[test]
    fn a_body_part_takes_over_the_old_ones_animation_constraint() {
        let (mut dom, character, asset) = body_and_leg();
        let held = part(&mut dom, character, "AnimationConstraint", "Hip");
        let ends = ["HumanoidRootPart", "LeftUpperLeg"].map(|name| {
            let p = dom.find_first_child(character, name, false).unwrap();
            dom.find_first_child(p, "LeftHipRigAttachment", false)
                .unwrap()
        });
        for (name, at) in ["Attachment0", "Attachment1"].into_iter().zip(ends) {
            dom.set_property_by_name(held, name, Value::Ref(Some(at.to_ref())))
                .unwrap();
        }
        put_on(&mut dom, character, Slot::Single(8), asset).unwrap();
        let leg = dom
            .find_first_child(character, "LeftUpperLeg", false)
            .unwrap();
        assert_eq!(rook_physics::joints::endpoints(&dom, held)[1], Some(leg));
    }

    #[test]
    fn a_body_part_takes_the_old_ones_place_joints_and_color() {
        let (mut dom, character, asset) = body_and_leg();
        let old = dom
            .find_first_child(character, "LeftUpperLeg", false)
            .unwrap();
        let put = put_on(&mut dom, character, Slot::Single(8), asset).unwrap();
        let PutOn::Done(new) = put else {
            panic!("{put:?}")
        };
        let leg = dom
            .find_first_child(character, "LeftUpperLeg", false)
            .unwrap();
        assert_eq!(new, [leg]);
        assert_ne!(leg, old);
        assert!(dom.is_destroyed(old));
        assert_eq!(dom.vector3_property(leg, "Size").unwrap().y, 3.0);
        assert_eq!(
            dom.color3_property(leg, "Color"),
            Some(rook_types::Color3::new(1.0, 0.0, 0.0))
        );
        let hip = dom
            .find_first_child(leg, "LeftHip", false)
            .expect("joint moved");
        assert_eq!(dom.ref_property(hip, "Part1"), Some(leg));
        assert_eq!(dom.cframe_property(hip, "C1").unwrap().position.y, 1.25);
        assert_eq!(dom.cframe_property(hip, "C0").unwrap().position.y, -1.0);
        let root = dom
            .find_first_child(character, "HumanoidRootPart", false)
            .unwrap();
        let drop = dom.cframe_property(root, "CFrame").unwrap().position.y
            - dom.cframe_property(leg, "CFrame").unwrap().position.y;
        assert!((drop - 2.25).abs() < 1e-5, "{drop}");
    }

    #[test]
    fn a_body_part_put_on_before_the_character_enters_keeps_its_own_collision() {
        let (mut dom, character, asset) = body_and_leg();
        let old = dom
            .find_first_child(character, "LeftUpperLeg", false)
            .unwrap();
        dom.set_property_by_name(old, "CanCollide", Value::Bool(false))
            .unwrap();
        put_on(&mut dom, character, Slot::Single(8), asset).unwrap();
        let leg = dom
            .find_first_child(character, "LeftUpperLeg", false)
            .unwrap();
        assert_eq!(dom.bool_property(leg, "CanCollide"), Some(true));
    }

    #[test]
    fn an_asset_with_nothing_to_wear_is_unusable() {
        let (mut dom, character, _) = body_and_leg();
        let empty = dom.create_by_name("Model").unwrap();
        for slot in [Slot::SHIRT, Slot::FACE, Slot::Accessory(0), Slot::Single(5)] {
            assert_eq!(
                put_on(&mut dom, character, slot, empty).unwrap(),
                PutOn::Unusable
            );
        }
    }

    #[test]
    fn clothing_replaces_the_same_class() {
        let (mut dom, character, _) = body_and_leg();
        let old = part(&mut dom, character, "Shirt", "Shirt");
        let asset = dom.create_by_name("Model").unwrap();
        part(&mut dom, asset, "Shirt", "Fancy");
        let PutOn::Done(new) = put_on(&mut dom, character, Slot::SHIRT, asset).unwrap() else {
            panic!()
        };
        assert!(dom.is_destroyed(old));
        assert_eq!(dom.parent(new[0]), Some(character));
        assert_eq!(dom.name(new[0]), "Fancy");
    }
}
