use super::*;

/// Where each skybox image goes, in [`Lighting::skybox`] order: (the
/// direction it covers, the image's right, the image's up), measured in
/// Studio 0.742 (2026-10-13) with six labeled images. The four sides are
/// upright and unmirrored seen from inside, the Left image at +X and the
/// Right one at -X (the opposite of what the names suggest); Up's image has
/// its top towards +X, Down's towards -X.
pub const SKYBOX_FACES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::Y, Vec3::NEG_Z, Vec3::X),
    (Vec3::Z, Vec3::NEG_X, Vec3::Y),
    (Vec3::NEG_Z, Vec3::X, Vec3::Y),
    (Vec3::X, Vec3::Z, Vec3::Y),
    (Vec3::NEG_X, Vec3::NEG_Z, Vec3::Y),
    (Vec3::NEG_Y, Vec3::NEG_Z, Vec3::NEG_X),
];

/// Scene lighting, mapped from the Lighting service.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Lighting {
    /// Unit vector pointing towards the sun, or towards the moon while
    /// the sun is down: where [`sun_color`](Self::sun_color) comes from.
    pub sun_direction: Vec3,
    /// sRGB colors.
    pub ambient: [f32; 3],
    pub outdoor_ambient: [f32; 3],
    /// The sun's (or moon's) light on a white face square to it, in
    /// Studio's light units per channel, `Brightness` included
    /// (docs/behavior/lighting/sun.md).
    pub sun_color: [f32; 3],
    pub fill_color: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub sky_top: [f32; 3],
    pub sky_horizon: [f32; 3],
    /// The sky below the horizon (the skybox's Down image).
    pub sky_bottom: [f32; 3],
    pub sky_tint: SkyTint,
    /// The skybox's six images, in [`SKYBOX_FACES`] order (Up, Back,
    /// Front, Left, Right, Down), drawn behind everything once all six
    /// are in [`Scene::images`]; `None` draws the plain sky color.
    pub skybox: Option<[ImageHash; 6]>,
    /// `Lighting.GlobalShadows`: false draws no shadows at all.
    pub global_shadows: bool,
    pub sun_shadow_maps: bool,
    #[cfg_attr(feature = "serde", serde(default))]
    pub pixel_lights: bool,
    /// `Lighting.EnvironmentSpecularScale`, 0 to 1: how much parts reflect
    /// the sky, and how far metals trade their diffuse light for it.
    pub environment_specular: f32,
    /// `Lighting.EnvironmentDiffuseScale`, 0 to 1: how much the sky lights
    /// surfaces (on top of Ambient), before [`sky_tint`](Self::sky_tint).
    pub environment_diffuse: f32,
    /// `Lighting.ExposureCompensation` as a multiplier on linear light
    /// (2 to the power of it), for everything drawn, the sky included.
    pub exposure: f32,
    /// The tone curve the frame goes through last
    /// (`ColorGradingEffect.TonemapperPreset`).
    pub tonemapper: Tonemapper,
    pub sky_haze: f32,
    /// Authored penumbra, 0 to 1.
    #[cfg_attr(feature = "serde", serde(default = "default_softness"))]
    pub shadow_softness: f32,
    #[cfg_attr(feature = "serde", serde(default))]
    pub own_sky: bool,
    #[cfg_attr(feature = "serde", serde(default))]
    pub sky_irradiance: Option<[[f32; 3]; 6]>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub air: Option<Air>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub sun_disc: Option<(ImageHash, f32)>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub moon: Option<Moon>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub stars: Stars,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SkyTint {
    pub low: [f32; 3],
    pub high: [f32; 3],
}

impl SkyTint {
    pub const DAY: Self = Self::even([1.0; 3]);

    pub const fn even(tint: [f32; 3]) -> Self {
        Self {
            low: tint,
            high: tint,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Moon {
    pub image: ImageHash,
    pub degrees: f32,
    pub direction: Vec3,
    pub brightness: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Stars {
    pub count: u32,
    pub opacity: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Air {
    pub density: f32,
    pub offset: f32,
    pub haze: f32,
    pub glare: f32,
    pub color: [f32; 3],
    pub decay: [f32; 3],
    pub start: f32,
}

impl Air {
    pub(crate) fn extinction(&self) -> f32 {
        (0.144_27 * self.density.powi(4)).max(1e-9)
    }

    pub(crate) fn glare_falloff(&self) -> [f32; 3] {
        self.decay
            .map(|c| 29.4 * (1.0 - c) / (1.0 + 2.9 * c + 6.3 * c * c))
    }

    pub(crate) fn sky_extinction(&self) -> f32 {
        if self.haze > 0.0 {
            0.0267 + 1.438 * (self.haze - 2.0).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub(crate) fn sky_falloff(&self) -> f32 {
        0.626 + 0.509 * self.haze
    }
}

/// `ColorGradingEffect.TonemapperPreset`: how light becomes the screen's
/// pixels (docs/behavior/lighting/tone-mapping.md).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Tonemapper {
    /// Studio's curve, which darkens the darks and rolls off the brights;
    /// places without a ColorGradingEffect get it too.
    #[default]
    Default,
    /// No curve: the light's square root is the pixel.
    Retro,
}

impl Lighting {
    /// Whether the sun shadows through the light voxels rather than the
    /// shadow map.
    pub fn sun_in_voxels(&self) -> bool {
        self.global_shadows && !self.sun_shadow_maps
    }
}

fn default_softness() -> f32 {
    0.5
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            sun_direction: Vec3::new(0.3, 0.8, 0.5).normalize(),
            ambient: [0.27; 3],
            outdoor_ambient: [0.27; 3],
            sun_color: [1.0; 3],
            fill_color: [0.0; 3],
            fog_color: [0.75; 3],
            fog_start: 0.0,
            fog_end: 100_000.0,
            sky_top: [0.36, 0.56, 0.86],
            sky_horizon: [0.75, 0.84, 0.95],
            sky_bottom: [0.75, 0.84, 0.95],
            sky_tint: SkyTint::DAY,
            sky_haze: 0.0,
            own_sky: false,
            sky_irradiance: None,
            air: None,
            sun_disc: None,
            moon: None,
            stars: Stars::default(),
            skybox: None,
            global_shadows: true,
            sun_shadow_maps: false,
            pixel_lights: false,
            environment_specular: 0.0,
            environment_diffuse: 0.0,
            exposure: 1.0,
            tonemapper: Tonemapper::Default,
            shadow_softness: default_softness(),
        }
    }
}

/// How a [`LocalLight`] shines.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LightShape {
    /// A PointLight: every way from `position`.
    Point,
    /// A SpotLight: a cone `angle` degrees across (`SpotLight.Angle`, 0 to
    /// 180) around `direction` (unit, the face it shines from).
    Spot { direction: Vec3, angle: f32 },
    /// A SurfaceLight: from a face of its part, centered at `position` with
    /// half sides `face`, over a cone `angle` degrees across around
    /// `direction` (unit, the face's normal).
    Surface {
        direction: Vec3,
        angle: f32,
        face: [Vec3; 2],
    },
}

/// A PointLight, SpotLight or SurfaceLight, placed in the world
/// (`docs/behavior/lighting/local-lights.md`). The renderer turns its Roblox properties
/// into light as Studio does.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LocalLight {
    pub position: Vec3,
    pub shape: LightShape,
    /// `Light.Color`, sRGB 0..1.
    pub color: [f32; 3],
    /// `Light.Brightness`.
    pub brightness: f32,
    /// `Range`, in studs.
    pub range: f32,
    /// `Light.Shadows`: parts block its light.
    pub shadows: bool,
    /// The box (min, max) of the part it hangs from, which doesn't block
    /// its light.
    pub part: (Vec3, Vec3),
}
