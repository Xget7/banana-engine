mod local;
mod post;
mod sky;
mod sun;

pub(super) use local::LightCache;
pub(crate) use post::post_effects;

use super::*;
use sky::{air, has_plain_default_sky, sky_tint};
use sun::{fill_light, light_at, light_direction, shift_tint};

fn at_hour<const N: usize>(table: &[(f32, [f32; N])], hours: f32) -> [f32; N] {
    let h = hours.rem_euclid(24.0);
    let next = table.partition_point(|&(at, _)| at <= h);
    let ((h0, a), (h1, b)) = (table[next - 1], table[next]);
    let t = (h - h0) / (h1 - h0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

pub(super) fn lighting(dom: &Dom) -> Lighting {
    let mut l = Lighting::default();
    let Some(id) = dom.find_service("Lighting") else {
        return l;
    };
    let sun = dom.sun_direction(id);
    let brightness = dom.float_property(id, "Brightness").unwrap_or(1.98);
    let hours = dom.clock(id).hours() as f32;
    let light = light_at(hours).map(|c| c * brightness);
    l.sun_direction = light_direction(sun);
    l.sun_color = light;
    let shift = |name| {
        dom.color3_property(id, name)
            .map_or([0.0; 3], Color3::to_array)
    };
    if sun.y > 0.0 {
        let tint = shift_tint(shift("ColorShift_Top"));
        l.sun_color = std::array::from_fn(|i| l.sun_color[i] * tint[i]);
    }
    l.fill_color = fill_light(light, shift("ColorShift_Bottom"));
    if let Some(c) = dom.color3_property(id, "Ambient").map(Color3::to_array) {
        l.ambient = c;
    }
    if let Some(c) = dom
        .color3_property(id, "OutdoorAmbient")
        .map(Color3::to_array)
    {
        l.outdoor_ambient = c;
    }
    if let Some(c) = dom.color3_property(id, "FogColor").map(Color3::to_array) {
        l.fog_color = c;
    }
    if let Some(s) = dom.float_property(id, "FogStart") {
        l.fog_start = s;
    }
    if let Some(e) = dom.float_property(id, "FogEnd") {
        l.fog_end = e;
    }
    // Off draws no shadows (Confirmed: creator-docs Lighting.GlobalShadows;
    // defaults to on).
    if let Some(s) = dom.bool_property(id, "GlobalShadows") {
        l.global_shadows = s;
    }
    if let Some(softness) = dom
        .float_property(id, "ShadowSoftness")
        .filter(|v| v.is_finite())
    {
        l.shadow_softness = softness.clamp(0.0, 1.0);
    }
    l.sun_shadow_maps = sun_shadow_maps(dom, id);
    l.pixel_lights = realistic(dom, id);
    l.air = air(dom, id);
    // Observed in Studio 0.742: a place saved without it reads 0, and at 0
    // nothing reflects the sky (docs/behavior/rendering/materials.md).
    l.environment_specular = dom
        .float_property(id, "EnvironmentSpecularScale")
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    // The sky lights surfaces as a second ambient, added to Ambient before
    // the tone curve (observed in Studio 0.742; docs/behavior/rendering/materials.md,
    // "The sky's diffuse light"). Read as 0 when unsaved, like
    // EnvironmentSpecularScale, so archived places are lit as before.
    l.environment_diffuse = dom
        .float_property(id, "EnvironmentDiffuseScale")
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    // Scales all light, the sky's too, about as a multiplier on linear
    // light: ExposureCompensation -0.6 took white SmoothPlastic under
    // Ambient alone from 179 to 148 and the sky from (85, 163, 202) to
    // (61, 129, 174) (observed in Studio 0.742; Approximation, as Studio
    // scales before its tone curve).
    l.exposure = dom
        .float_property(id, "ExposureCompensation")
        .unwrap_or(0.0)
        .exp2();
    l.tonemapper = tonemapper(dom, id);
    l.sky_tint = sky_tint(hours);
    l.sky_haze = f32::from(u8::from(has_plain_default_sky(dom, id)));
    l.sky_bottom = l.sky_horizon;
    l
}

fn saved(dom: &Dom, lighting: InstanceId, name: &str) -> bool {
    dom.property_id(lighting, name)
        .is_some_and(|property| dom.is_set(lighting, property))
}

fn realistic(dom: &Dom, lighting: InstanceId) -> bool {
    if saved(dom, lighting, "LightingStyle") {
        dom.enum_item_property(lighting, "LightingStyle") == Some("Realistic")
    } else {
        dom.enum_item_property(lighting, "Technology") == Some("Future")
    }
}

fn sun_shadow_maps(dom: &Dom, lighting: InstanceId) -> bool {
    let quality = if saved(dom, lighting, "PrioritizeLightingQuality") {
        dom.bool_property(lighting, "PrioritizeLightingQuality") == Some(true)
    } else {
        matches!(
            dom.enum_item_property(lighting, "Technology"),
            Some("ShadowMap" | "Future")
        )
    };
    realistic(dom, lighting) || quality
}

/// The tone curve of the first enabled ColorGradingEffect in Lighting
/// (`TonemapperPreset`: Default 0, Retro 1); without one, Studio's default
/// curve (measured: the Ambient ramp of places without one follows it;
/// docs/behavior/lighting/tone-mapping.md).
fn tonemapper(dom: &Dom, lighting: InstanceId) -> rook_render::Tonemapper {
    let grading = dom.children(lighting).iter().copied().find(|&c| {
        dom.class_name(c) == "ColorGradingEffect" && dom.bool_property(c, "Enabled").unwrap_or(true)
    });
    match grading.and_then(|c| dom.enum_item_property(c, "TonemapperPreset")) {
        Some("Retro") => rook_render::Tonemapper::Retro,
        _ => rook_render::Tonemapper::Default,
    }
}

impl SceneCache {
    pub(super) fn lighting(&mut self, dom: &Dom) -> Lighting {
        let mut l = lighting(dom);
        self.sky(dom, &mut l);
        l
    }
}

#[cfg(test)]
mod tests;
