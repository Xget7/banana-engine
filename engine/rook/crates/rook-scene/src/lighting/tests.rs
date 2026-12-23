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

#[test]
fn color_shifts_tint_the_sun_and_the_fill_as_studio_does() {
    let lit = |top: [f32; 3], bottom: [f32; 3]| {
        let mut dom = Dom::new();
        let id = dom.get_service("Lighting").unwrap();
        for (name, [r, g, b]) in [("ColorShift_Top", top), ("ColorShift_Bottom", bottom)] {
            let property = dom.property_id(id, name).unwrap();
            let color = Color3::new(r, g, b);
            dom.load_property(id, property, Value::Color3(color));
        }
        let l = lighting(&dom);
        (l.sun_color, l.fill_color)
    };
    let (sun, fill) = lit([0.0; 3], [0.0; 3]);
    assert!((fill[0] / sun[0] - 0.4).abs() < 1e-3, "{fill:?} {sun:?}");
    let red = [1.0, 0.0, 0.0];
    let (top_sun, top_fill) = lit(red, [0.0; 3]);
    let (bottom_sun, bottom_fill) = lit([0.0; 3], red);
    assert_eq!((top_fill, bottom_sun), (fill, sun));
    for (shifted, plain) in [(top_sun, sun), (bottom_fill, fill)] {
        let ratio: [f32; 3] = std::array::from_fn(|i| shifted[i] / plain[i]);
        assert!((ratio[0] - 2.4).abs() < 0.05, "{ratio:?}");
        assert!((ratio[1] - 0.4).abs() < 0.05, "{ratio:?}");
        assert!((ratio[2] - 0.4).abs() < 0.05, "{ratio:?}");
    }
}
