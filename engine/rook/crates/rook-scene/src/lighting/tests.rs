use rook_types::{Content, Value};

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

#[test]
fn the_sun_is_colored_by_the_hour_and_gives_way_to_the_moon_as_in_studio() {
    let studio = [
        (4.0, 41.7, [0.013, 0.013, 0.013]),
        (5.5, 41.7, [0.0023, 0.0023, 0.0023]),
        (6.1, 41.7, [0.21, 0.206, 0.0]),
        (6.333, 0.0, [0.4, 0.416, 0.153]),
        (12.5, 41.7, [0.503, 0.503, 0.503]),
        (17.6, 50.0, [0.217, 0.217, 0.208]),
        (17.667, 0.0, [0.09, 0.09, 0.081]),
        (17.9, 41.7, [0.009, 0.0043, 0.0035]),
        (18.4, 41.7, [0.0089, 0.0073, 0.0072]),
        (19.5, 41.7, [0.0126, 0.0126, 0.0126]),
        (0.0, 0.0, [0.0363, 0.0363, 0.0363]),
    ];
    let lit = |hours: f32, latitude: f32| {
        let mut dom = Dom::new();
        let id = dom.get_service("Lighting").unwrap();
        let seconds = (hours * 3600.0).round() as u32;
        let time = format!(
            "{:02}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        );
        dom.set_property_by_name(id, "TimeOfDay", Value::String(time.into()))
            .unwrap();
        dom.set_property_by_name(id, "GeographicLatitude", Value::Float32(latitude))
            .unwrap();
        dom.set_property_by_name(id, "Brightness", Value::Float32(1.0))
            .unwrap();
        let sun = dom.sun_direction(id);
        (sun, lighting(&dom))
    };
    for (hours, latitude, expected) in studio {
        let light = lit(hours, latitude).1.sun_color;
        for (ours, theirs) in light.into_iter().zip(expected) {
            let off = (ours.sqrt() - f32::sqrt(theirs)).abs();
            assert!(off < 0.02, "{hours}: {light:?} {expected:?}");
        }
    }
    for (hours, latitude, moon) in [
        (4.75, 41.7, true),
        (4.8, 41.7, false),
        (19.2, 41.7, false),
        (19.25, 41.7, true),
        (20.0, 80.0, false),
    ] {
        let (sun, l) = lit(hours, latitude);
        let expected = if moon {
            rook_types::moon_direction(sun)
        } else {
            sun
        };
        assert!(l.sun_direction.distance(expected) < 1e-3, "{hours}");
    }
}

#[test]
fn only_the_default_sky_without_atmosphere_is_hazed() {
    let haze = |child: Option<(&str, Option<&str>)>| {
        let mut dom = Dom::new();
        let id = dom.get_service("Lighting").unwrap();
        if let Some((class, up)) = child {
            let made = dom.create_by_name(class).unwrap();
            dom.set_parent(made, Some(id)).unwrap();
            if let Some(up) = up {
                let property = dom.property_id(made, "SkyboxUpContent").unwrap();
                dom.set_property(
                    made,
                    property,
                    Value::Content(Content::from_uri(up.to_owned())),
                )
                .unwrap();
            }
        }
        lighting(&dom).sky_haze
    };
    assert_eq!(haze(None), 1.0);
    assert_eq!(haze(Some(("Sky", None))), 1.0);
    assert_eq!(haze(Some(("Sky", Some("rbxassetid://1")))), 0.0);
    assert_eq!(haze(Some(("Atmosphere", None))), 0.0);
}

#[test]
fn an_atmosphere_is_read_with_its_properties() {
    let mut dom = Dom::new();
    let id = dom.get_service("Lighting").unwrap();
    assert_eq!(lighting(&dom).air, None);
    let made = dom.create_by_name("Atmosphere").unwrap();
    dom.set_parent(made, Some(id)).unwrap();
    let property = dom.property_id(made, "Density").unwrap();
    dom.set_property(made, property, Value::Float32(0.3))
        .unwrap();
    assert_eq!(lighting(&dom).air.map(|air| air.density), Some(0.3));
}
