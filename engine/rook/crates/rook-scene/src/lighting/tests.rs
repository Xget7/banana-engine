use rook_types::Value;

use super::*;

const REALISTIC: u32 = 0;
const SOFT: u32 = 1;
const VOXEL: u32 = 1;
const COMPATIBILITY: u32 = 2;
const SHADOW_MAP: u32 = 3;
const FUTURE: u32 = 4;

fn sharp_sun(style: Option<u32>, quality: Option<bool>, technology: Option<u32>) -> bool {
    let mut dom = Dom::new();
    let id = dom.get_service("Lighting").unwrap();
    let saved = [
        ("LightingStyle", style.map(Value::Enum)),
        ("PrioritizeLightingQuality", quality.map(Value::Bool)),
        ("Technology", technology.map(Value::Enum)),
        ("GlobalShadows", Some(Value::Bool(true))),
    ];
    for (name, value) in saved {
        if let Some(value) = value {
            let property = dom.property_id(id, name).unwrap();
            dom.load_property(id, property, value);
        }
    }
    !lighting(&dom).sun_in_voxels()
}

#[test]
fn style_or_quality_gives_the_sun_shadow_maps() {
    assert!(sharp_sun(Some(REALISTIC), Some(false), None));
    assert!(sharp_sun(Some(REALISTIC), Some(true), None));
    assert!(sharp_sun(Some(SOFT), Some(true), None));
    assert!(!sharp_sun(Some(SOFT), Some(false), None));
    assert!(!sharp_sun(None, None, None));
}

#[test]
fn technology_stands_in_for_properties_a_place_does_not_save() {
    assert!(!sharp_sun(None, None, Some(VOXEL)));
    assert!(!sharp_sun(None, None, Some(COMPATIBILITY)));
    assert!(sharp_sun(None, None, Some(SHADOW_MAP)));
    assert!(sharp_sun(None, None, Some(FUTURE)));
    assert!(!sharp_sun(Some(SOFT), Some(false), Some(FUTURE)));
    assert!(sharp_sun(Some(SOFT), Some(true), Some(VOXEL)));
}
