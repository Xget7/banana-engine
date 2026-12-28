//! Loading and saving Roblox place and model files.
//!
//! Wraps `rbx_binary` and `rbx_xml`, with Rook's reflection database.
//! Both decoders map legacy serialized names to canonical properties (for
//! example `size` → `Size`) and run the database's migrations, the same way
//! Studio upgrades old files on load. Properties neither decoder recognizes
//! are kept, so saving a file never silently drops data.
//!
//! Legacy XML (roughly 2006–2010) that `rbx_xml` rejects is retried through
//! the [`legacy`] upgrade pass, and binary files with a property stored as an
//! older type through `retype`. Files that load normally are never rewritten.
//!
//! Decoders are run behind a panic guard: a corrupt file produces a
//! [`LoadError`], never a crash.

mod attribute_refs;
mod binary_types;
mod chunks;
mod compare;
mod compiled;
mod convert;
mod generated;
pub mod legacy;
mod normalize;
mod property_types;
mod replaced_text;
mod retype;
mod transforms;
mod xml;
mod xml_text;

pub use compare::{CompareOptions, Difference, compare, compare_with};
pub use compiled::{CompiledScript, compiled_scripts};
pub use convert::{
    Converted, Placing, Tree, copy_into_dom, from_dom, from_dom_keeping, into_dom, keep_replaced,
};
pub use generated::{copy_serialized_into_dom, embed_generated_meshes};
pub use property_types::{
    INVALID_UTF8, OmittedAttribute, OmittedProperty, SkippedProperty, unread_warning,
};
pub use xml_text::XML_FORBIDDEN;

use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};

use rbx_dom_weak::WeakDom;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `.rbxl` / `.rbxm`
    Binary,
    /// `.rbxlx` / `.rbxmx`
    Xml,
}

impl Format {
    pub fn detect(bytes: &[u8]) -> Option<Self> {
        let start = trim_start(bytes);
        if start.starts_with(b"<roblox!") {
            Some(Self::Binary)
        } else if start.starts_with(b"<roblox") || start.starts_with(b"<?xml") {
            Some(Self::Xml)
        } else {
            None
        }
    }
}

/// Skip a UTF-8 byte-order mark and leading whitespace (seen in hand-edited XML files).
fn trim_start(bytes: &[u8]) -> &[u8] {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    &bytes[start..]
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("not a Roblox place or model file")]
    UnknownFormat,
    #[error("binary decode failed: {0}")]
    Binary(String),
    #[error("XML decode failed: {0}")]
    Xml(String),
    #[error("decoder panicked: {0}")]
    Panicked(String),
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("binary encode failed: {0}")]
    Binary(String),
    #[error("XML encode failed: {0}")]
    Xml(String),
    #[error("encoder panicked: {0}")]
    Panicked(String),
}

#[derive(Debug)]
pub struct Saved {
    pub bytes: Vec<u8>,
    pub omitted: Vec<OmittedProperty>,
    pub omitted_attributes: Vec<OmittedAttribute>,
    pub replaced: Vec<SkippedProperty>,
    pub unwritten: Vec<SkippedProperty>,
}

#[derive(Debug)]
pub struct Loaded {
    pub format: Format,
    /// The decoded tree. Its root is a placeholder; the file's top-level
    /// instances are the root's children.
    pub dom: WeakDom,
    /// Set when the file needed the legacy XML upgrade pass to load.
    pub legacy: Option<legacy::LegacyUpgrade>,
    pub skipped: Vec<SkippedProperty>,
}

impl Loaded {
    pub fn save(&self, format: Format) -> Result<Saved, SaveError> {
        save_keeping(&self.dom, &self.skipped, format)
    }

    /// The source of each script in the file (Scripts, LocalScripts and
    /// ModuleScripts), for compiling ahead of running them.
    pub fn script_sources(&self) -> impl Iterator<Item = &str> {
        let source = "Source".into();
        self.dom.descendants().filter_map(move |i| {
            if !matches!(i.class.as_str(), "Script" | "LocalScript" | "ModuleScript") {
                return None;
            }
            match i.properties.get(&source)? {
                rbx_types::Variant::String(s) => Some(s.as_str()),
                _ => None,
            }
        })
    }
}

pub fn load(bytes: &[u8]) -> Result<Loaded, LoadError> {
    let mut loaded = load_serialized(bytes)?;
    normalize::drop_generated_references(&mut loaded.dom);
    Ok(loaded)
}

pub fn load_serialized(bytes: &[u8]) -> Result<Loaded, LoadError> {
    let mut loaded = load_decoded(bytes)?;
    if loaded.format == Format::Binary
        && (loaded.skipped.iter()).any(|skip| skip.type_name == INVALID_UTF8)
    {
        let located = replaced_text::read(bytes, &loaded.dom)?;
        loaded.skipped.retain(|skip| skip.type_name != INVALID_UTF8);
        loaded.skipped.extend(located);
    }
    Ok(loaded)
}

fn load_decoded(bytes: &[u8]) -> Result<Loaded, LoadError> {
    let format = Format::detect(bytes).ok_or(LoadError::UnknownFormat)?;
    match decode(bytes, format) {
        Ok((dom, skipped)) => Ok(Loaded {
            format,
            dom,
            legacy: None,
            skipped,
        }),
        Err(LoadError::Binary(original)) if original.starts_with("Type mismatch") => {
            load_retyped(bytes).map_err(|retry| match retry {
                Some(e) => LoadError::Binary(format!("{original} (retyping also failed: {e})")),
                None => LoadError::Binary(original),
            })
        }
        Err(LoadError::Xml(original)) => load_legacy_xml(bytes).map_err(|retry| {
            // Report the original failure; mention the retry only if it got further.
            match retry {
                Some(e) => LoadError::Xml(format!("{original} (legacy upgrade also failed: {e})")),
                None => LoadError::Xml(original),
            }
        }),
        Err(e) => Err(e),
    }
}

/// Retry an XML file through the legacy upgrade. `Err(None)` means the file
/// had nothing to upgrade, so the original error stands.
fn load_legacy_xml(bytes: &[u8]) -> Result<Loaded, Option<String>> {
    let (upgraded, report) = guard(|| legacy::upgrade(bytes))
        .map_err(Some)?
        .map_err(|e| Some(e.to_string()))?;
    if !report.changed_anything() {
        return Err(None);
    }
    let (mut dom, skipped) = decode(&upgraded, Format::Xml).map_err(|e| Some(e.to_string()))?;
    legacy::restore_control_chars(&mut dom, &report);
    Ok(Loaded {
        format: Format::Xml,
        dom,
        legacy: Some(report),
        skipped,
    })
}

/// Retry a binary file with its properties stored as older types
/// rewritten. `Err(None)` means there was nothing to rewrite, so the
/// original error stands. (`rbx_binary`'s errors are opaque: its type
/// mismatch is told from its message.)
fn load_retyped(bytes: &[u8]) -> Result<Loaded, Option<String>> {
    let retyped = retype::retype(bytes, rook_reflection::rbx_database())
        .map_err(|e| Some(e.to_string()))?
        .ok_or(None)?;
    let (mut dom, skipped) =
        decode(&retyped.bytes, Format::Binary).map_err(|e| Some(e.to_string()))?;
    retyped.restore(&mut dom);
    Ok(Loaded {
        format: Format::Binary,
        dom,
        legacy: None,
        skipped,
    })
}

fn decode(bytes: &[u8], format: Format) -> Result<(WeakDom, Vec<SkippedProperty>), LoadError> {
    let db = rook_reflection::rbx_database();
    let (retagged, unread) = if format == Format::Xml {
        property_types::read_content_maps(bytes)
    } else {
        (None, Vec::new())
    };
    let bytes = retagged.as_deref().unwrap_or(bytes);
    let (prepared, block) = if format == Format::Xml {
        xml::protect_control_characters(bytes)
    } else {
        (None, None)
    };
    let source = prepared.as_deref().unwrap_or(bytes);
    let mut dom = guard(|| match format {
        Format::Binary => rbx_binary::Deserializer::new()
            .reflection_database(db)
            .deserialize(Cursor::new(source))
            .map_err(|e| LoadError::Binary(e.to_string())),
        Format::Xml => {
            let options = rbx_xml::DecodeOptions::new()
                .reflection_database(db)
                .property_behavior(rbx_xml::DecodePropertyBehavior::ReadUnknown);
            rbx_xml::from_reader(Cursor::new(source), options)
                .map_err(|e| LoadError::Xml(e.to_string()))
        }
    })
    .map_err(LoadError::Panicked)??;
    if let Some(block) = block {
        xml::restore_control_characters(&mut dom, block);
    }
    let mut skipped = match format {
        Format::Binary => binary_types::read_skipped(bytes, &mut dom)?,
        Format::Xml => property_types::locate(&dom, unread),
    };
    attribute_refs::restore(
        (format == Format::Binary).then_some(bytes),
        &mut dom,
        &mut skipped,
    )?;
    normalize::after_load(&mut dom);
    Ok((dom, skipped))
}

/// Save the root's children of `dom` in the given format.
pub fn save(dom: &WeakDom, format: Format) -> Result<Vec<u8>, SaveError> {
    Ok(refuse_omissions(save_with_report(dom, format)?, format)?.bytes)
}

pub fn save_keeping(
    dom: &WeakDom,
    skipped: &[SkippedProperty],
    format: Format,
) -> Result<Saved, SaveError> {
    let mut saved = refuse_omissions(save_with_report(dom, format)?, format)?;
    let mut held = replaced_text::held(dom, skipped);
    if format == Format::Binary && !held.is_empty() {
        saved.bytes = replaced_text::restore(&saved.bytes, dom, &mut held)
            .map_err(|e| SaveError::Binary(e.to_string()))?;
    }
    saved.replaced.append(&mut held);
    property_types::restore_xml(dom, &mut saved, skipped, format);
    Ok(saved)
}

fn refuse_omissions(saved: Saved, format: Format) -> Result<Saved, SaveError> {
    if let Some(omitted) = saved.omitted_attributes.first() {
        let reason = omitted.to_string();
        return Err(match format {
            Format::Binary => SaveError::Binary(reason),
            Format::Xml => SaveError::Xml(reason),
        });
    }
    if let Some(omitted) = saved.omitted.first() {
        let reason = format!(
            "saving would omit {}.{} ({} omissions). Use save_with_report to inspect the conversion",
            omitted.class,
            omitted.property,
            saved.omitted.len()
        );
        return Err(match format {
            Format::Binary => SaveError::Binary(reason),
            Format::Xml => SaveError::Xml(reason),
        });
    }
    Ok(saved)
}

pub fn without_xml_forbidden_text(dom: &WeakDom) -> Option<WeakDom> {
    xml_text::clean(dom).0
}

pub fn save_with_report(dom: &WeakDom, format: Format) -> Result<Saved, SaveError> {
    let db = rook_reflection::rbx_database();
    let prepared = normalize::before_save(dom, format)?;
    let dom = prepared.dom.as_ref().unwrap_or(dom);
    let (cleaned, replaced) = match format {
        Format::Xml => xml_text::clean(dom),
        Format::Binary => (None, Vec::new()),
    };
    let dom = cleaned.as_ref().unwrap_or(dom);
    let refs = dom.root().children().to_vec();
    let saved = guard(|| {
        let mut out = Vec::new();
        match format {
            Format::Binary => rbx_binary::Serializer::new()
                .reflection_database(db)
                .serialize(&mut out, dom, &refs)
                .map_err(|e| SaveError::Binary(e.to_string()))?,
            Format::Xml => {
                let options = rbx_xml::EncodeOptions::new()
                    .reflection_database(db)
                    .property_behavior(rbx_xml::EncodePropertyBehavior::WriteUnknown);
                rbx_xml::to_writer(&mut out, dom, &refs, options)
                    .map_err(|e| SaveError::Xml(e.to_string()))?;
            }
        }
        Ok(out)
    })
    .map_err(SaveError::Panicked)??;
    let bytes = match format {
        Format::Xml => {
            xml::preserve_control_characters(property_types::write_content_maps(dom, saved))
        }
        Format::Binary => {
            let saved = prepared.exact_rotations.restore(saved)?;
            if prepared.observed_content_map {
                binary_types::write_observed_content_map(&saved)?
            } else {
                saved
            }
        }
    };
    Ok(Saved {
        bytes,
        omitted: prepared.omitted,
        omitted_attributes: prepared.omitted_attributes,
        replaced,
        unwritten: Vec::new(),
    })
}

/// Run `f`, converting a panic into its message.
fn guard<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|payload| {
        payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbx_dom_weak::InstanceBuilder;
    use rbx_types::{Variant, Vector3};

    fn sample_dom() -> WeakDom {
        let part = InstanceBuilder::new("Part")
            .with_name("Brick")
            .with_property("Size", Vector3::new(4.0, 1.2, 2.0))
            .with_property("Anchored", true);
        let model = InstanceBuilder::new("Model")
            .with_name("Thing")
            .with_child(part);
        WeakDom::new(InstanceBuilder::new("DataModel").with_child(model))
    }

    #[test]
    fn detects_formats() {
        assert_eq!(Format::detect(b"<roblox!\x89\xff"), Some(Format::Binary));
        assert_eq!(Format::detect(b"<roblox version=\"4\">"), Some(Format::Xml));
        assert_eq!(Format::detect(b"\xEF\xBB\xBF  <roblox>"), Some(Format::Xml));
        assert_eq!(Format::detect(b"PK\x03\x04"), None);
    }

    #[test]
    fn round_trips_both_formats() {
        let dom = sample_dom();
        for format in [Format::Binary, Format::Xml] {
            let bytes = save(&dom, format).unwrap();
            let loaded = load(&bytes).unwrap();
            assert_eq!(loaded.format, format);
            let diffs = compare(&dom, &loaded.dom);
            assert!(diffs.is_empty(), "{format:?}: {diffs:#?}");
            let part = loaded
                .dom
                .descendants()
                .find(|i| i.class == "Part")
                .expect("part survives");
            assert_eq!(
                part.properties.get(&"Anchored".into()),
                Some(&Variant::Bool(true))
            );
        }
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        assert!(matches!(load(b"hello"), Err(LoadError::UnknownFormat)));
        let mut truncated = save(&sample_dom(), Format::Binary).unwrap();
        truncated.truncate(40);
        assert!(load(&truncated).is_err());
    }

    #[test]
    fn an_attribute_a_file_cannot_store_is_left_out_and_reported() {
        let mut attributes = rbx_types::Attributes::new();
        attributes.insert("Kept".into(), Variant::Float64(1.0));
        attributes.insert("Owner".into(), Variant::Ref(rbx_types::Ref::none()));
        let dom = WeakDom::new(
            InstanceBuilder::new("DataModel").with_child(
                InstanceBuilder::new("Folder").with_name("Box").with_child(
                    InstanceBuilder::new("Folder")
                        .with_name("Item")
                        .with_property("Attributes", attributes),
                ),
            ),
        );
        let report = "cannot save attribute Owner on Box.Item: \
                      the file encoding of an instance reference is unknown";
        for (format, expected, count) in [
            (Format::Binary, &[][..], 2),
            (Format::Xml, &[report][..], 1),
        ] {
            let saved = save_with_report(&dom, format).unwrap();
            let omitted: Vec<String> = (saved.omitted_attributes.iter())
                .map(ToString::to_string)
                .collect();
            assert_eq!(omitted, expected);
            let loaded = load(&saved.bytes).unwrap();
            let item = (loaded.dom.descendants())
                .find(|i| i.name == "Item")
                .unwrap();
            let Some(Variant::Attributes(kept)) = item.properties.get(&"Attributes".into()) else {
                panic!("{:?}", item.properties);
            };
            assert_eq!(kept.iter().count(), count);
        }
    }
}
