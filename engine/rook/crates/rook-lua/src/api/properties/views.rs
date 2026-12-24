//! Properties that are views of others: unserialized aliases, BrickColor
//! views of Color3s, legacy content strings over Content, and reference
//! properties that take one class.

use std::sync::LazyLock;

use rbx_types::VariantType;
use rook_dom::InstanceId;
use rook_reflection::{PropertyId, PropertyKind, PropertyType, Serialization};
use rook_types::Value;

use crate::runtime::world::World;
/// Unserialized properties that read and write another property of the
/// same object, found by comparing the database's serialization data.
pub(super) const SAME_AS: &[(&str, &str, &str)] = &[
    ("Humanoid", "Health", "Health_XML"),
    ("IntConstrainedValue", "Value", "ConstrainedValue"),
    ("DoubleConstrainedValue", "Value", "ConstrainedValue"),
    ("Sound", "Pitch", "PlaybackSpeed"),
    // Observed: the deprecated MaxDistance reads and sets
    // RollOffMaxDistance (EmitterSize is RollOffMinDistance's alias in the
    // database already).
    ("Sound", "MaxDistance", "RollOffMaxDistance"),
    ("Sound", "MinDistance", "RollOffMinDistance"),
    ("GuiObject", "Transparency", "BackgroundTransparency"),
    ("GuiBase2d", "Localize", "AutoLocalize"),
    (
        "BallSocketConstraint",
        "MaxFrictionTorque",
        "MaxFrictionTorqueXml",
    ),
    // Read-only for scripts. Observed in Studio 0.742: a MeshPart saved
    // with InitialSize reads it as MeshSize, and one saved without reads
    // (0, 0, 0) even after its mesh loads.
    ("MeshPart", "MeshSize", "InitialSize"),
    // Unions too (observed: a small place's unions read their InitialSize).
    ("PartOperation", "MeshSize", "InitialSize"),
    // Files save a truss's Style as `style`, a property of its own in the
    // database (a large older place's NoSupports trusses read back the default).
    ("TrussPart", "Style", "style"),
    // The older name of an AudioPlayer's asset (creator-docs
    // AudioPlayer.AssetId, deprecated for Asset); files save Asset.
    ("AudioPlayer", "AssetId", "Asset"),
    ("AudioSearchParams", "AudioSubtype", "AudioSubType"),
];

/// BrickColor views of Color3 properties: reads give the nearest
/// BrickColor, writes store the BrickColor's color.
pub(super) const BRICK_COLOR_OF: &[(&str, &str, &str)] = &[
    ("BasePart", "BrickColor", "Color"),
    ("BodyColors", "HeadColor", "HeadColor3"),
    ("BodyColors", "LeftArmColor", "LeftArmColor3"),
    ("BodyColors", "LeftLegColor", "LeftLegColor3"),
    ("BodyColors", "RightArmColor", "RightArmColor3"),
    ("BodyColors", "RightLegColor", "RightLegColor3"),
    ("BodyColors", "TorsoColor", "TorsoColor3"),
    ("GuiObject", "BackgroundColor", "BackgroundColor3"),
    ("GuiObject", "BorderColor", "BorderColor3"),
    ("GuiBase3d", "Color", "Color3"),
    ("TextBox", "TextColor", "TextColor3"),
    ("TextButton", "TextColor", "TextColor3"),
    ("TextLabel", "TextColor", "TextColor3"),
];

/// The `Content` property a legacy string content property is a view of:
/// `MeshId` of `MeshContent`, `Texture` of `TextureContent`, `SoundId` of
/// `AudioContent` and so on. Files store only the `Content` one (the
/// database marks each legacy property as migrating to it), and in Studio
/// both read the same value. A table by property id, so the check costs
/// one lookup per read.
pub(crate) fn content_view(property: PropertyId) -> Option<PropertyId> {
    static VIEWS: LazyLock<Vec<Option<PropertyId>>> = LazyLock::new(|| {
        let db = rook_reflection::database();
        (0..db.property_count())
            .map(|i| {
                let p = db.property(PropertyId(i as u32));
                let PropertyKind::Canonical(Serialization::Migrate { to }) = &p.kind else {
                    return None;
                };
                let [target] = to.as_slice() else {
                    return None;
                };
                let target = db.find_canonical_property(p.owner, target)?;
                let content = PropertyType::Value(VariantType::Content);
                (p.ty == PropertyType::Value(VariantType::ContentId) && target.ty == content)
                    .then_some(target.id)
            })
            .collect()
    });
    VIEWS.get(property.0 as usize).copied().flatten()
}

/// What setting a legacy content property stores: backslashes in an
/// `rbxasset://` path become slashes (observed in Studio 0.742 for every
/// content property tried: `rbxasset://Textures\Face.PNG` reads back as
/// `rbxasset://Textures/Face.PNG`), and an empty string is no content.
pub(crate) fn content_value(url: &str) -> Value {
    if url.is_empty() {
        return Value::Content(rook_types::Content::none());
    }
    let url = match url.strip_prefix("rbxasset://") {
        Some(path) => format!("rbxasset://{}", path.replace('\\', "/")),
        None => url.to_owned(),
    };
    Value::Content(rook_types::Content::from_uri(url))
}

pub(super) fn is_text_object(w: &World, id: InstanceId) -> bool {
    matches!(w.dom.class_name(id), "TextLabel" | "TextButton" | "TextBox")
}

pub(super) fn view<'a>(
    w: &World,
    id: InstanceId,
    name: &str,
    table: &'a [(&str, &str, &str)],
) -> Option<&'a str> {
    table
        .iter()
        .find(|(class, prop, _)| *prop == name && w.dom.is_a(id, class))
        .map(|(_, _, target)| *target)
}

/// The property `name` is another name for (`Health_XML` for `Health`),
/// else `name`'s own.
fn aliased(w: &World, id: InstanceId, name: &str) -> Option<PropertyId> {
    w.dom
        .property_id(id, view(w, id, name, SAME_AS).unwrap_or(name))
}

/// The `Content` property reads and writes of `name` go to: its own
/// content view's, or that of the property it's another name for
/// (`AssetId` is `Asset`, a view of `AudioContent`).
pub(crate) fn content_target(w: &World, id: InstanceId, name: &str) -> Option<PropertyId> {
    content_view(aliased(w, id, name)?)
}

/// The stored property whose changes a property's changed signal hears:
/// the one a view reads (`Health_XML` for `Health`, `AudioContent` for
/// `SoundId` and `AssetId`), else the property itself.
pub(crate) fn stored_property(w: &World, id: InstanceId, name: &str) -> Option<PropertyId> {
    let pid = aliased(w, id, name)?;
    Some(content_view(pid).unwrap_or(pid))
}

/// The name `Changed` gives a stored property scripts can't see
/// (`Health_XML` changes as `Health`).
pub(crate) fn changed_name(w: &World, id: InstanceId, stored: &'static str) -> &'static str {
    view_name(&w.dom, id, stored)
}

pub(crate) fn view_name(dom: &rook_dom::Dom, id: InstanceId, stored: &'static str) -> &'static str {
    SAME_AS
        .iter()
        .find(|(class, _, target)| *target == stored && dom.is_a(id, class))
        .filter(|_| {
            super::is_constrained(dom, id)
                || dom.property_id(id, stored).is_some_and(|p| {
                    dom.database().property(p).scriptability == rook_reflection::Scriptability::None
                })
        })
        .map_or(stored, |(_, view, _)| *view)
}

/// Studio's error for an instance of the wrong class given to a reference
/// property, by the class the API dump declares for it (observed for
/// `Sound.SoundGroup`: "Expected SoundGroup got Part for
/// Sound.SoundGroup."; Inference for the others).
pub(crate) fn referent_class(w: &World, id: InstanceId, name: &str) -> Option<&'static str> {
    let db = w.dom.database();
    let property = db.find_canonical_property(w.dom.get(id)?.class, name)?;
    rook_reflection::members()
        .classes
        .get(db.class(property.owner).name)?
        .property_classes
        .get(property.name)
        .map(|class| &**class)
}

pub(crate) fn wrong_ref_class(
    w: &World,
    id: InstanceId,
    name: &str,
    written: &str,
    value: &Value,
) -> Option<String> {
    let Value::Ref(Some(r)) = value else {
        return None;
    };
    let target = w.dom.get(InstanceId::from_ref(*r))?;
    let db = w.dom.database();
    let class = referent_class(w, id, name)?;
    let expected = db.class_by_name(class)?.id;
    (target.unknown_class.is_none() && !db.is_a(target.class, expected)).then(|| {
        format!(
            "Expected {class} got {} for {}.{written}.",
            db.class(target.class).name,
            w.dom.class_name(id)
        )
    })
}
