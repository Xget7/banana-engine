//! Canonical values across the decoders and encoders.
//!
//! `rbx_binary` and `rbx_xml` are written around their own reflection database
//! and DOM conventions, which differ from Rook's at a few edges:
//!
//! * A `BasePart.Color` property in a file is stored as `Color3uint8`, and both
//!   decoders leave that `Color3uint8` value in the tree instead of converting
//!   it to the canonical `Color3` property type.
//! * Unknown classes have no reflection descriptors, so their serialized
//!   `AttributesSerialize` and `Tags` string properties come back as
//!   `BinaryString`, and a `Variant::Attributes` property on an unknown class
//!   cannot be encoded by `rbx_binary` at all.
//! * `rbx_xml` gives an out-of-tree `Ref` a fresh referent id instead of nil.
//!
//! These are normalized on the way in and out so a loaded tree uses Rook's
//! canonical property types and a saved file carries the same references and
//! attributes Studio reads.

use rbx_dom_weak::{Instance, InstanceBuilder, Ustr, UstrMap, WeakDom};
use rbx_types::{
    Attributes, BinaryString, ContentType, Ref, SharedString, Tags, Variant, VariantType,
};

use crate::attribute_refs;
use crate::binary_types::{has_observed_grid_version, is_observed_content_map, only_terrain};
use crate::property_types::{
    OBSERVED_CONTENT_MAP_TEXT, OmittedAttribute, OmittedProperty, is_content_map,
    is_empty_content_map,
};
use crate::transforms::{ExactRotations, exact_attributes};
use crate::{Format, SaveError};

type PropertyEdits = (Vec<Ustr>, Vec<(Ustr, Variant)>);

#[derive(Default)]
pub(crate) struct Prepared {
    pub(crate) dom: Option<WeakDom>,
    pub(crate) omitted: Vec<OmittedProperty>,
    pub(crate) omitted_attributes: Vec<OmittedAttribute>,
    pub(crate) observed_content_map: bool,
    pub(crate) exact_rotations: ExactRotations,
}

pub(crate) fn drop_generated_references(dom: &mut WeakDom) {
    let refs: Vec<Ref> = dom.descendants().map(Instance::referent).collect();
    for referent in refs {
        let Some(instance) = dom.get_by_ref_mut(referent) else {
            continue;
        };
        instance
            .properties
            .remove(&crate::generated::MESH_PROPERTY.into());
        crate::generated::empty_generated_references(instance);
    }
}

/// Canonicalize a tree produced by either decoder.
pub(crate) fn after_load(dom: &mut WeakDom) {
    let db = rook_reflection::database();
    let refs: Vec<Ref> = dom.descendants().map(Instance::referent).collect();
    for referent in refs {
        let Some(instance) = dom.get_by_ref(referent) else {
            continue;
        };
        let class = db.class_by_name(instance.class.as_str());

        let mut color_properties = Vec::new();
        let mut int_properties = Vec::new();
        if let Some(class) = class {
            for (name, value) in &instance.properties {
                if let Variant::Float32(number) = value
                    && number.fract() == 0.0
                    && number.abs() <= 16_777_216.0
                    && let Some(property) = db.find_canonical_property(class.id, name.as_str())
                    && matches!(
                        property.ty,
                        rook_reflection::PropertyType::Value(VariantType::Int32)
                    )
                {
                    int_properties.push((*name, *number as i32));
                }
                if matches!(value, Variant::Color3uint8(_))
                    && let Some(property) = db.find_canonical_property(class.id, name.as_str())
                    && matches!(
                        property.ty,
                        rook_reflection::PropertyType::Value(VariantType::Color3)
                    )
                {
                    color_properties.push(*name);
                }
            }
        }
        let attributes_key: Ustr = "AttributesSerialize".into();
        let tags_key: Ustr = "Tags".into();
        let loaded_attributes = if class.is_none() {
            match instance.properties.get(&attributes_key) {
                Some(Variant::BinaryString(bytes)) => {
                    let bytes: &[u8] = bytes.as_ref();
                    Attributes::from_reader(bytes).ok()
                }
                _ => None,
            }
        } else {
            None
        };
        let loaded_tags = if class.is_none() {
            match instance.properties.get(&tags_key) {
                Some(Variant::BinaryString(bytes)) => {
                    let bytes: &[u8] = bytes.as_ref();
                    Tags::decode(bytes).ok()
                }
                Some(Variant::SharedString(bytes)) => Tags::decode(bytes.as_ref()).ok(),
                _ => None,
            }
        } else {
            None
        };

        if color_properties.is_empty()
            && int_properties.is_empty()
            && loaded_attributes.is_none()
            && loaded_tags.is_none()
        {
            continue;
        }
        let Some(instance) = dom.get_by_ref_mut(referent) else {
            continue;
        };
        for name in color_properties {
            if let Some(value) = instance.properties.get_mut(&name)
                && let Variant::Color3uint8(color) = *value
            {
                *value = Variant::Color3(color.into());
            }
        }
        for (name, number) in int_properties {
            instance.properties.insert(name, Variant::Int32(number));
        }
        if let Some(attributes) = loaded_attributes {
            instance.properties.remove(&attributes_key);
            instance
                .properties
                .insert("Attributes".into(), Variant::Attributes(attributes));
        }
        if let Some(tags) = loaded_tags {
            instance.properties.insert(tags_key, Variant::Tags(tags));
        }
    }
}

/// A copy of `dom` ready for an encoder, when its properties need adaptation:
/// out-of-tree references become nil, and `Attributes` values the binary
/// encoder cannot stand in for become their serialized string. Its `dom` is
/// `None` when the tree can be encoded as is.
pub(crate) fn before_save(dom: &WeakDom, format: Format) -> Result<Prepared, SaveError> {
    let mut prepared = Prepared::default();
    if format == Format::Binary {
        prepared.exact_rotations = ExactRotations::unused_in(dom);
    }
    let reachable: rustc_hash::FxHashSet<Ref> = dom.descendants().map(Instance::referent).collect();
    let db = rook_reflection::database();
    let mut edits: rustc_hash::FxHashMap<Ref, PropertyEdits> = rustc_hash::FxHashMap::default();

    let mut referents = None;

    for instance in dom.descendants() {
        let class = db.class_by_name(instance.class.as_str());
        let mut removed = Vec::new();
        let mut changed = Vec::new();
        for (name, value) in &instance.properties {
            let known_attributes = class.is_some_and(|class| {
                let Some(property) = db.find_canonical_property(class.id, name.as_str()) else {
                    return false;
                };
                matches!(
                    property.ty,
                    rook_reflection::PropertyType::Value(VariantType::Attributes)
                ) && !matches!(
                    property.kind,
                    rook_reflection::PropertyKind::Canonical(
                        rook_reflection::Serialization::DoesNotSerialize
                    )
                )
            });
            if format == Format::Xml
                && matches!(
                    value,
                    Variant::Content(content)
                        if matches!(content.value(), ContentType::Object(_))
                )
            {
                return Err(SaveError::Xml(format!(
                    "Content object reference on {}.{} cannot be stored in XML",
                    instance.class, name
                )));
            }
            match value {
                Variant::String(text)
                    if format == Format::Binary
                        && is_content_map(instance.class.as_str(), name.as_str()) =>
                {
                    if !is_empty_content_map(text) {
                        return Err(SaveError::Binary(format!(
                            "the populated content map on {}.{} has no known binary encoding, \
                             only XML can store it",
                            instance.class, name
                        )));
                    }
                    removed.push(*name);
                    if text == OBSERVED_CONTENT_MAP_TEXT
                        && has_observed_grid_version(instance)
                        && only_terrain(dom).is_some()
                    {
                        prepared.observed_content_map = true;
                    } else {
                        prepared.omitted.push(omitted(instance, *name, value));
                    }
                }
                Variant::BinaryString(values)
                    if is_content_map(instance.class.as_str(), name.as_str()) =>
                {
                    if !is_observed_content_map(values.as_ref()) {
                        let message = format!(
                            "the binary content map on {}.{} has an unverified layout",
                            instance.class, name
                        );
                        return Err(match format {
                            Format::Binary => SaveError::Binary(message),
                            Format::Xml => SaveError::Xml(message),
                        });
                    }
                    removed.push(*name);
                    if format == Format::Binary && only_terrain(dom).is_some() {
                        prepared.observed_content_map = true;
                    } else if format == Format::Xml
                        && has_observed_grid_version(instance)
                        && only_terrain(dom).is_some()
                    {
                        let text = OBSERVED_CONTENT_MAP_TEXT.to_owned();
                        changed.push((*name, Variant::String(text)));
                    } else {
                        prepared.omitted.push(omitted(instance, *name, value));
                    }
                }
                Variant::BinaryString(bytes)
                    if class.is_some_and(|class| {
                        db.find_canonical_property(class.id, name.as_str())
                            .is_some_and(|property| {
                                matches!(
                                    property.ty,
                                    rook_reflection::PropertyType::Value(VariantType::SharedString)
                                )
                            })
                    }) =>
                {
                    let bytes = SharedString::new(AsRef::<[u8]>::as_ref(bytes).to_vec());
                    changed.push((*name, Variant::SharedString(bytes)));
                }
                Variant::CFrame(value) if format == Format::Binary => {
                    if let Some(marked) = prepared.exact_rotations.mark(value) {
                        changed.push((*name, Variant::CFrame(marked)));
                    }
                }
                Variant::OptionalCFrame(Some(value)) if format == Format::Binary => {
                    if let Some(marked) = prepared.exact_rotations.mark(value) {
                        changed.push((*name, Variant::OptionalCFrame(Some(marked))));
                    }
                }
                Variant::Ref(target) if target.is_some() && !reachable.contains(target) => {
                    changed.push((*name, Variant::Ref(Ref::none())));
                }
                Variant::Attributes(attributes) => {
                    let failed = |error: String| {
                        let message = format!(
                            "Attributes on {}.{} could not be encoded: {error}",
                            instance.class, name
                        );
                        match format {
                            Format::Binary => SaveError::Binary(message),
                            Format::Xml => SaveError::Xml(message),
                        }
                    };
                    let kept = storable(attributes, format);
                    if kept.is_some() {
                        omit_attributes(dom, instance, attributes, format, &mut prepared);
                    }
                    let attributes = kept.as_ref().unwrap_or(attributes);
                    let exact = if attributes
                        .iter()
                        .any(|(_, value)| value.ty() == VariantType::Ref)
                    {
                        let referents =
                            referents.get_or_insert_with(|| attribute_refs::binary_referents(dom));
                        Some(attribute_refs::encode(attributes, referents).map_err(failed)?)
                    } else {
                        exact_attributes(attributes).map_err(failed)?
                    };
                    if known_attributes && exact.is_none() {
                        if let Some(kept) = &kept {
                            changed.push((*name, Variant::Attributes(kept.clone())));
                        }
                        continue;
                    }
                    let buffer = if let Some(buffer) = exact {
                        buffer
                    } else {
                        let mut buffer = Vec::new();
                        attributes
                            .to_writer(&mut buffer)
                            .map_err(|error| failed(error.to_string()))?;
                        buffer
                    };
                    let value = Variant::BinaryString(BinaryString::from(buffer));
                    if (class.is_none() || known_attributes) && name.as_str() == "Attributes" {
                        removed.push(*name);
                        changed.push(("AttributesSerialize".into(), value));
                    } else {
                        changed.push((*name, value));
                    }
                }
                _ => {}
            }
        }
        if !removed.is_empty() || !changed.is_empty() {
            edits.insert(instance.referent(), (removed, changed));
        }
    }
    if edits.is_empty() {
        return Ok(prepared);
    }

    let mut copy = WeakDom::new(clone_builder(dom, dom.root_ref()));
    for instance in dom.descendants() {
        let mut properties: UstrMap<Variant> = instance.properties.clone();
        if let Some((removed, changed)) = edits.get(&instance.referent()) {
            for name in removed {
                properties.remove(name);
            }
            for (name, value) in changed {
                properties.insert(*name, value.clone());
            }
        }
        copy.get_by_ref_mut(instance.referent())
            .expect("cloned instance exists")
            .properties = properties;
    }
    prepared.dom = Some(copy);
    Ok(prepared)
}

fn can_store(value: &Variant, format: Format) -> bool {
    matches!(value.ty(), VariantType::Ref if format == Format::Binary)
        || matches!(
            value.ty(),
            VariantType::BinaryString
                | VariantType::Bool
                | VariantType::BrickColor
                | VariantType::CFrame
                | VariantType::Color3
                | VariantType::ColorSequence
                | VariantType::EnumItem
                | VariantType::Float32
                | VariantType::Float64
                | VariantType::Font
                | VariantType::Int32
                | VariantType::NumberRange
                | VariantType::NumberSequence
                | VariantType::Rect
                | VariantType::String
                | VariantType::UDim
                | VariantType::UDim2
                | VariantType::Vector2
                | VariantType::Vector3
        )
}

fn storable(attributes: &Attributes, format: Format) -> Option<Attributes> {
    if (attributes.iter()).all(|(_, value)| can_store(value, format)) {
        return None;
    }
    let mut kept = Attributes::new();
    for (name, value) in (attributes.iter()).filter(|(_, value)| can_store(value, format)) {
        kept.insert(name.clone(), value.clone());
    }
    Some(kept)
}

fn omit_attributes(
    dom: &WeakDom,
    instance: &Instance,
    attributes: &Attributes,
    format: Format,
    prepared: &mut Prepared,
) {
    let mut names: Vec<&str> =
        std::iter::successors(Some(instance), |i| dom.get_by_ref(i.parent()))
            .take_while(|i| i.referent() != dom.root_ref())
            .map(|i| i.name.as_str())
            .collect();
    names.reverse();
    let full_name = names.join(".");
    for (name, value) in (attributes.iter()).filter(|(_, value)| !can_store(value, format)) {
        prepared.omitted_attributes.push(OmittedAttribute {
            referent: instance.referent(),
            instance: full_name.clone(),
            attribute: name.clone(),
            value_type: value.ty(),
        });
    }
}

fn omitted(instance: &Instance, property: Ustr, value: &Variant) -> OmittedProperty {
    OmittedProperty {
        referent: instance.referent(),
        class: instance.class.to_string(),
        property: property.to_string(),
        value: value.clone(),
    }
}

pub(crate) fn clone_builder(dom: &WeakDom, referent: Ref) -> InstanceBuilder {
    let instance = dom.get_by_ref(referent).expect("referent exists");
    let mut builder = InstanceBuilder::new(instance.class)
        .with_referent(referent)
        .with_name(instance.name.clone());
    for &child in instance.children() {
        builder.add_child(clone_builder(dom, child));
    }
    builder
}
