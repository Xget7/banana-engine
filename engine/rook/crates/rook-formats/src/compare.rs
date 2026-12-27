//! Structural comparison of two trees, used to verify round trips.
//!
//! Instances are matched by position (same parent, same child index), so a
//! reordering shows up as a difference. Referent properties are compared by
//! which instance they point to, not by their raw IDs.

use rustc_hash::FxHashMap;

use rbx_dom_weak::WeakDom;
use rbx_types::{Attributes, ContentType, PhysicalProperties, Ref, Variant, VariantType};

use crate::binary_types::is_observed_content_map;
use crate::property_types::{OBSERVED_CONTENT_MAP_TEXT, is_content_map};

#[derive(Debug, Clone, PartialEq)]
pub enum Difference {
    ClassChanged {
        path: String,
        from: String,
        to: String,
    },
    NameChanged {
        path: String,
        from: String,
        to: String,
    },
    ChildCountChanged {
        path: String,
        from: usize,
        to: usize,
    },
    PropertyMissing {
        path: String,
        property: String,
    },
    PropertyAdded {
        path: String,
        property: String,
    },
    PropertyChanged {
        path: String,
        property: String,
        from: String,
        to: String,
    },
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CompareOptions {
    /// Relative tolerance for float components. `None` means exact.
    ///
    /// Roblox's XML writer stores fewer significant digits than the binary
    /// format, so binary-versus-XML comparisons need a small tolerance.
    pub float_tolerance: Option<f32>,
}

/// Compare the trees under each DOM's root exactly. An empty result means they match.
pub fn compare(a: &WeakDom, b: &WeakDom) -> Vec<Difference> {
    compare_with(a, b, CompareOptions::default())
}

pub fn compare_with(a: &WeakDom, b: &WeakDom, options: CompareOptions) -> Vec<Difference> {
    let mut pairing = Pairing {
        a,
        b,
        pairs: Vec::new(),
        diffs: Vec::new(),
    };
    pairing.pair_children(a.root_ref(), b.root_ref(), "");
    let Pairing {
        pairs, mut diffs, ..
    } = pairing;
    let ref_map: FxHashMap<Ref, Ref> = pairs.iter().map(|(ra, rb, _)| (*ra, *rb)).collect();

    for (ra, rb, path) in &pairs {
        let ia = a.get_by_ref(*ra).expect("paired ref exists");
        let ib = b.get_by_ref(*rb).expect("paired ref exists");
        let mut keys: Vec<_> = ia.properties.keys().chain(ib.properties.keys()).collect();
        keys.sort_unstable_by(|x, y| x.as_str().cmp(y.as_str()));
        keys.dedup();
        for key in keys {
            match (ia.properties.get(key), ib.properties.get(key)) {
                // An empty attribute or tag list means the same as none.
                (Some(v), None) | (None, Some(v)) if is_empty_collection(v) => {}
                (Some(_), None) => diffs.push(Difference::PropertyMissing {
                    path: path.clone(),
                    property: key.to_string(),
                }),
                (None, Some(_)) => diffs.push(Difference::PropertyAdded {
                    path: path.clone(),
                    property: key.to_string(),
                }),
                (Some(va), Some(vb)) => {
                    if !values_match(va, vb, &ref_map, options)
                        && !(is_content_map(ia.class.as_str(), key.as_str())
                            && same_empty_content_map(va, vb))
                    {
                        diffs.push(Difference::PropertyChanged {
                            path: path.clone(),
                            property: key.to_string(),
                            from: format!("{va:?}"),
                            to: format!("{vb:?}"),
                        });
                    }
                }
                (None, None) => unreachable!("key came from one of the maps"),
            }
        }
    }
    diffs
}

fn same_empty_content_map(a: &Variant, b: &Variant) -> bool {
    matches!(
        (a, b),
        (Variant::String(text), Variant::BinaryString(bytes))
        | (Variant::BinaryString(bytes), Variant::String(text))
            if text == OBSERVED_CONTENT_MAP_TEXT && is_observed_content_map(bytes.as_ref())
    )
}

fn is_empty_collection(v: &Variant) -> bool {
    match v {
        Variant::Attributes(a) => a.iter().next().is_none(),
        Variant::Tags(t) => t.is_empty(),
        _ => false,
    }
}

/// Instances paired by position, and the differences in the tree's shape.
struct Pairing<'a> {
    a: &'a WeakDom,
    b: &'a WeakDom,
    pairs: Vec<(Ref, Ref, String)>,
    diffs: Vec<Difference>,
}

impl Pairing<'_> {
    fn pair_children(&mut self, pa: Ref, pb: Ref, path: &str) {
        let (a, b) = (self.a, self.b);
        let ca = a.get_by_ref(pa).expect("parent exists").children();
        let cb = b.get_by_ref(pb).expect("parent exists").children();
        if ca.len() != cb.len() {
            self.diffs.push(Difference::ChildCountChanged {
                path: if path.is_empty() {
                    "<root>".into()
                } else {
                    path.to_owned()
                },
                from: ca.len(),
                to: cb.len(),
            });
        }
        for (index, (&ra, &rb)) in ca.iter().zip(cb).enumerate() {
            let ia = a.get_by_ref(ra).expect("child exists");
            let ib = b.get_by_ref(rb).expect("child exists");
            let child_path = if path.is_empty() {
                format!("{}[{index}]", ia.name)
            } else {
                format!("{path}.{}[{index}]", ia.name)
            };
            if ia.class != ib.class {
                self.diffs.push(Difference::ClassChanged {
                    path: child_path.clone(),
                    from: ia.class.to_string(),
                    to: ib.class.to_string(),
                });
            }
            if ia.name != ib.name {
                self.diffs.push(Difference::NameChanged {
                    path: child_path.clone(),
                    from: ia.name.clone(),
                    to: ib.name.clone(),
                });
            }
            self.pairs.push((ra, rb, child_path.clone()));
            self.pair_children(ra, rb, &child_path);
        }
    }
}

fn values_match(
    a: &Variant,
    b: &Variant,
    ref_map: &FxHashMap<Ref, Ref>,
    options: CompareOptions,
) -> bool {
    if let Some(tolerance) = options.float_tolerance
        && let Some(matched) = matches_with_tolerance(a, b, tolerance)
    {
        return matched;
    }
    match (a, b) {
        (Variant::Ref(ra), Variant::Ref(rb)) => refs_match(ra, rb, ref_map),
        (Variant::Content(ca), Variant::Content(cb)) => match (ca.value(), cb.value()) {
            (ContentType::None, ContentType::None) => true,
            (ContentType::Uri(x), ContentType::Uri(y)) => x == y,
            (ContentType::Object(ra), ContentType::Object(rb)) => refs_match(ra, rb, ref_map),
            _ => false,
        },
        // Files store the full set of terrain material colors and encode
        // attribute values into one binary blob; the decoded map may include
        // defaults that were implicit before saving, and attribute text comes
        // back as BinaryString. Their canonical bytes are what the file holds.
        (Variant::MaterialColors(x), Variant::MaterialColors(y)) => x.encode() == y.encode(),
        (Variant::Attributes(x), Variant::Attributes(y)) => {
            x.len() == y.len()
                && plain_attribute_bytes(x).is_some_and(|bx| plain_attribute_bytes(y) == Some(bx))
                && x.iter().all(|(name, value)| {
                    !matches!(value, Variant::CFrame(_) | Variant::Ref(_))
                        || (y.get(name.as_str()))
                            .is_some_and(|other| values_match(value, other, ref_map, options))
                })
        }
        // Derived float equality treats NaN != NaN, but a NaN that survives a
        // round trip unchanged is a match. Comparing debug output handles NaN
        // in any nested position (CFrames, sequences, and so on).
        _ => a == b || (a.ty() == b.ty() && format!("{a:?}") == format!("{b:?}")),
    }
}

fn plain_attribute_bytes(attributes: &Attributes) -> Option<Vec<u8>> {
    let mut plain = Attributes::new();
    for (name, value) in attributes.iter() {
        if value.ty() != VariantType::Ref {
            plain.insert(name.clone(), value.clone());
        }
    }
    let mut out = Vec::new();
    plain.to_writer(&mut out).ok().map(|()| out)
}

fn refs_match(ra: &Ref, rb: &Ref, ref_map: &FxHashMap<Ref, Ref>) -> bool {
    if ra.is_none() || rb.is_none() {
        ra.is_none() == rb.is_none()
    } else {
        // A ref to something outside the saved tree can't be mapped;
        // treat both-unmapped as equal.
        ref_map.get(ra).is_none_or(|mapped| mapped == rb)
    }
}

fn floats_close(x: f32, y: f32, tolerance: f32) -> bool {
    x == y
        || (x.is_nan() && y.is_nan())
        || (x - y).abs() <= tolerance * x.abs().max(y.abs()).max(1.0)
}

/// Tolerance comparisons for types containing both floats and exact fields,
/// plus the all-float types in [`float_components`]. `None` means the pair is
/// not a same-type tolerant case and normal equality applies.
fn matches_with_tolerance(a: &Variant, b: &Variant, tolerance: f32) -> Option<bool> {
    match (a, b) {
        (Variant::UDim(x), Variant::UDim(y)) => {
            Some(x.offset == y.offset && floats_close(x.scale, y.scale, tolerance))
        }
        (Variant::UDim2(x), Variant::UDim2(y)) => Some(
            x.x.offset == y.x.offset
                && x.y.offset == y.y.offset
                && floats_close(x.x.scale, y.x.scale, tolerance)
                && floats_close(x.y.scale, y.y.scale, tolerance),
        ),
        (Variant::Ray(x), Variant::Ray(y)) => Some(
            floats_close(x.origin.x, y.origin.x, tolerance)
                && floats_close(x.origin.y, y.origin.y, tolerance)
                && floats_close(x.origin.z, y.origin.z, tolerance)
                && floats_close(x.direction.x, y.direction.x, tolerance)
                && floats_close(x.direction.y, y.direction.y, tolerance)
                && floats_close(x.direction.z, y.direction.z, tolerance),
        ),
        (Variant::PhysicalProperties(x), Variant::PhysicalProperties(y)) => Some(match (x, y) {
            (PhysicalProperties::Default, PhysicalProperties::Default) => true,
            (PhysicalProperties::Custom(x), PhysicalProperties::Custom(y)) => {
                floats_close(x.density(), y.density(), tolerance)
                    && floats_close(x.friction(), y.friction(), tolerance)
                    && floats_close(x.elasticity(), y.elasticity(), tolerance)
                    && floats_close(x.friction_weight(), y.friction_weight(), tolerance)
                    && floats_close(x.elasticity_weight(), y.elasticity_weight(), tolerance)
                    && floats_close(x.acoustic_absorption(), y.acoustic_absorption(), tolerance)
            }
            _ => false,
        }),
        _ => {
            let (fa, fb) = (float_components(a)?, float_components(b)?);
            Some(
                a.ty() == b.ty()
                    && fa.len() == fb.len()
                    && fa
                        .iter()
                        .zip(&fb)
                        .all(|(x, y)| floats_close(*x, *y, tolerance)),
            )
        }
    }
}

/// The float components of value types made entirely of floats.
fn float_components(v: &Variant) -> Option<Vec<f32>> {
    Some(match v {
        Variant::Float32(f) => vec![*f],
        #[allow(clippy::cast_possible_truncation)]
        Variant::Float64(f) => vec![*f as f32],
        Variant::Vector2(v) => vec![v.x, v.y],
        Variant::Vector3(v) => vec![v.x, v.y, v.z],
        Variant::Color3(c) => vec![c.r, c.g, c.b],
        Variant::NumberRange(r) => vec![r.min, r.max],
        Variant::Rect(r) => vec![r.min.x, r.min.y, r.max.x, r.max.y],
        Variant::CFrame(cf) => {
            let (p, m) = (cf.position, cf.orientation);
            vec![
                p.x, p.y, p.z, m.x.x, m.x.y, m.x.z, m.y.x, m.y.y, m.y.z, m.z.x, m.z.y, m.z.z,
            ]
        }
        Variant::NumberSequence(s) => s
            .keypoints
            .iter()
            .flat_map(|k| [k.time, k.value, k.envelope])
            .collect(),
        Variant::ColorSequence(s) => s
            .keypoints
            .iter()
            .flat_map(|k| [k.time, k.color.r, k.color.g, k.color.b])
            .collect(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbx_dom_weak::InstanceBuilder;

    #[test]
    fn detects_changes() {
        let a = WeakDom::new(
            InstanceBuilder::new("DataModel").with_child(
                InstanceBuilder::new("Part")
                    .with_name("P")
                    .with_property("Anchored", true),
            ),
        );
        let b = WeakDom::new(
            InstanceBuilder::new("DataModel").with_child(
                InstanceBuilder::new("Part")
                    .with_name("Q")
                    .with_property("Anchored", false),
            ),
        );
        let diffs = compare(&a, &b);
        assert!(
            diffs
                .iter()
                .any(|d| matches!(d, Difference::NameChanged { .. }))
        );
        assert!(
            diffs
                .iter()
                .any(|d| matches!(d, Difference::PropertyChanged { .. }))
        );
    }

    #[test]
    fn nan_matches_nan() {
        let nan = Variant::Float32(f32::NAN);
        assert!(values_match(
            &nan,
            &nan,
            &FxHashMap::default(),
            CompareOptions::default()
        ));
    }

    #[test]
    fn tolerance_applies_only_when_requested() {
        let a = Variant::Float32(0.080_367_394);
        let b = Variant::Float32(0.080_367_4);
        let exact = CompareOptions::default();
        let loose = CompareOptions {
            float_tolerance: Some(1e-5),
        };
        assert!(!values_match(&a, &b, &FxHashMap::default(), exact));
        assert!(values_match(&a, &b, &FxHashMap::default(), loose));
        assert!(!values_match(
            &a,
            &Variant::Float32(0.09),
            &FxHashMap::default(),
            loose
        ));
    }

    #[test]
    fn tolerance_covers_mixed_float_and_exact_types() {
        use rbx_types::{Ray, UDim, UDim2, Vector3};

        let loose = CompareOptions {
            float_tolerance: Some(1e-5),
        };
        let matches = |a, b| values_match(&a, &b, &FxHashMap::default(), loose);
        assert!(matches(
            Variant::UDim(UDim::new(0.080_367_394, 4)),
            Variant::UDim(UDim::new(0.080_367_4, 4))
        ));
        assert!(!matches(
            Variant::UDim(UDim::new(0.080_367_394, 4)),
            Variant::UDim(UDim::new(0.080_367_4, 5))
        ));
        assert!(matches(
            Variant::UDim2(UDim2::new(UDim::new(0.5, 1), UDim::new(0.25, 2))),
            Variant::UDim2(UDim2::new(UDim::new(0.5, 1), UDim::new(0.250_000_1, 2)))
        ));
        let ray = |x| {
            Variant::Ray(Ray::new(
                Vector3::new(x, 0.0, 0.0),
                Vector3::new(0.0, 1.0, 0.0),
            ))
        };
        assert!(matches(ray(0.080_367_394), ray(0.080_367_4)));
        assert!(!matches(ray(0.080_367_394), ray(0.080_3)));
    }

    #[test]
    fn canonical_material_colors_and_attributes_match() {
        use rbx_types::{Attributes, BinaryString, Color3uint8, MaterialColors, TerrainMaterials};

        let mut partial = MaterialColors::new();
        partial.set_color(TerrainMaterials::Grass, Color3uint8::new(10, 20, 30));
        let decoded = MaterialColors::decode(&partial.encode()).unwrap();
        assert!(values_match(
            &Variant::MaterialColors(partial.clone()),
            &Variant::MaterialColors(decoded),
            &FxHashMap::default(),
            CompareOptions::default()
        ));

        let text = Attributes::new().with("Greeting", "hello");
        let binary = Attributes::new().with("Greeting", BinaryString::from(b"hello".to_vec()));
        assert!(values_match(
            &Variant::Attributes(text.clone()),
            &Variant::Attributes(binary),
            &FxHashMap::default(),
            CompareOptions::default()
        ));
        let other = Attributes::new().with("Greeting", "goodbye");
        assert!(!values_match(
            &Variant::Attributes(text),
            &Variant::Attributes(other),
            &FxHashMap::default(),
            CompareOptions::default()
        ));
    }
}
