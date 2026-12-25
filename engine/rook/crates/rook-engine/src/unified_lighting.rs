use rook_dom::{Dom, DomError, InstanceId};
use rook_types::Value;

const UNIFIED: &str = "RBX_LightingTechnologyUnifiedMigration";

const REALISTIC: u32 = 0;
const SOFT: u32 = 1;

const VOXEL: u32 = 1;
const COMPATIBILITY: u32 = 2;
const SHADOW_MAP: u32 = 3;
const FUTURE: u32 = 4;

const RETRO: u32 = 1;

pub(crate) fn migrate(dom: &mut Dom) -> Result<(), DomError> {
    let Some(lighting) = dom.find_service("Lighting") else {
        return Ok(());
    };
    let technology = match saved(dom, lighting, "Technology") {
        Some(Value::Enum(technology)) => Some(technology),
        _ => None,
    };
    let style = saved(dom, lighting, "LightingStyle");
    let quality = saved(dom, lighting, "PrioritizeLightingQuality");
    let unified = dom.attribute(lighting, UNIFIED) == Some(&Value::Bool(true));
    let made_for_unified =
        !unified && technology.is_none() && (style.is_some() || quality.is_some());
    let technology = technology.unwrap_or(COMPATIBILITY);

    let (style, quality) = if unified || made_for_unified {
        (
            style.unwrap_or(Value::Enum(REALISTIC)),
            quality.unwrap_or(Value::Bool(true)),
        )
    } else {
        let style = if technology == FUTURE {
            REALISTIC
        } else {
            SOFT
        };
        let quality = matches!(technology, SHADOW_MAP | FUTURE);
        (Value::Enum(style), Value::Bool(quality))
    };
    load(dom, lighting, "LightingStyle", style);
    load(dom, lighting, "PrioritizeLightingQuality", quality);
    dom.set_attribute(lighting, UNIFIED, Some(Value::Bool(true)))?;

    if technology == COMPATIBILITY && !made_for_unified {
        keep_compatibility_look(dom, lighting)?;
    }
    load(dom, lighting, "Technology", Value::Enum(VOXEL));
    Ok(())
}

fn load(dom: &mut Dom, id: InstanceId, name: &str, value: Value) {
    if let Some(property) = dom.property_id(id, name) {
        dom.load_property(id, property, value);
    }
}

fn saved(dom: &Dom, id: InstanceId, name: &str) -> Option<Value> {
    let property = dom.property_id(id, name)?;
    dom.is_set(id, property)
        .then(|| dom.property(id, property))
        .flatten()
}

fn keep_compatibility_look(dom: &mut Dom, lighting: InstanceId) -> Result<(), DomError> {
    let float = |dom: &Dom, name| dom.float_property(lighting, name).unwrap_or(0.0);
    let brightness = float(dom, "Brightness");
    let exposure = float(dom, "ExposureCompensation");
    for (name, value) in [
        ("RBX_BackupBrightness", Value::Float32(brightness)),
        ("RBX_BackupExposureCompensation", Value::Float32(exposure)),
        ("RBX_LightingCompatibilityMigrated", Value::Bool(true)),
        (
            "RBX_OriginalTechnologyOnFileLoad",
            Value::Int32(COMPATIBILITY as i32),
        ),
    ] {
        dom.set_attribute(lighting, name, Some(value))?;
    }
    let brightness = Value::Float32(unified_brightness(brightness));
    load(dom, lighting, "Brightness", brightness);
    load(dom, lighting, "ExposureCompensation", Value::Float32(0.0));

    let grading = match dom.find_first_child_of_class(lighting, "ColorGradingEffect") {
        Some(grading) => grading,
        None => add(dom, lighting, "ColorGradingEffect", "ColorGrading")?,
    };
    load(dom, grading, "TonemapperPreset", Value::Enum(RETRO));
    if dom
        .find_first_child_of_class(lighting, "BloomEffect")
        .is_none()
    {
        let bloom = add(dom, lighting, "BloomEffect", "Bloom")?;
        for (name, value) in [("Intensity", 0.0), ("Size", 24.0), ("Threshold", 0.95)] {
            load(dom, bloom, name, Value::Float32(value));
        }
    }
    Ok(())
}

fn add(dom: &mut Dom, parent: InstanceId, class: &str, name: &str) -> Result<InstanceId, DomError> {
    let id = dom.create_by_name(class)?;
    dom.set_name(id, name.into())?;
    dom.set_parent(id, Some(parent))?;
    Ok(id)
}

const BRIGHTNESS: &[(f32, f32)] = &[
    (0.0, 0.0),
    (0.49999, 0.723_05),
    (0.5, 0.560_574_3),
    (0.65, 0.560_574_3),
    (0.7, 1.411_538_2),
    (0.96, 1.411_538_2),
    (1.0, 1.981_249_2),
    (1.1, 1.981_249_2),
    (1.15, 2.362_664_5),
    (1.2, 2.362_664_5),
    (1.24, 2.618_017_7),
    (1.3, 2.618_017_7),
    (1.4, 2.788_973_8),
    (1.5, 2.980_052_5),
    (1.6, 3.031_352_3),
    (1.75, 3.114_390_1),
    (1.9, 3.129_001_6),
    (2.0, 3.133_386_4),
    (2.1, 3.134_702),
    (2.25, 3.135_215_3),
    (3.0, 3.135_266),
];

fn unified_brightness(old: f32) -> f32 {
    let next = BRIGHTNESS.partition_point(|&(at, _)| at <= old);
    match (
        next.checked_sub(1).map(|i| BRIGHTNESS[i]),
        BRIGHTNESS.get(next),
    ) {
        (Some((x0, y0)), Some(&(x1, y1))) => y0 + (y1 - y0) * (old - x0) / (x1 - x0),
        (Some((_, last)), None) => last,
        (None, _) => 0.0,
    }
}
