use super::*;
use rook_render::{Air, Moon, SKYBOX_FACES, SkyTint, Stars};
use rook_types::Value;

/// The skybox images of a Sky, in the order Up, Back, Front, Left, Right,
/// Down (`rook_render::SKYBOX_FACES`): (`Content` property, legacy name).
pub(super) const SKYBOX: [(&str, &str); 6] = [
    ("SkyboxUpContent", "SkyboxUp"),
    ("SkyboxBackContent", "SkyboxBk"),
    ("SkyboxFrontContent", "SkyboxFt"),
    ("SkyboxLeftContent", "SkyboxLf"),
    ("SkyboxRightContent", "SkyboxRt"),
    ("SkyboxDownContent", "SkyboxDn"),
];

/// The sky a place shows without a Sky, or with one missing an image: the
/// skybox in Roblox's packages or install
/// (`PlatformContent/pc/textures/sky/sky512_*.tex`, DDS files), in
/// [`SKYBOX`] order. Without those, Rook's own plain sky.
pub(super) const DEFAULT_SKYBOX: [&str; 6] = [
    "rbxasset://textures/sky/sky512_up.tex",
    "rbxasset://textures/sky/sky512_bk.tex",
    "rbxasset://textures/sky/sky512_ft.tex",
    "rbxasset://textures/sky/sky512_lf.tex",
    "rbxasset://textures/sky/sky512_rt.tex",
    "rbxasset://textures/sky/sky512_dn.tex",
];

const DEFAULT_SUN: &str = "rbxasset://sky/sun.jpg";
const DEFAULT_MOON: &str = "rbxasset://sky/moon.jpg";
const DEFAULT_STARS: i32 = 3000;

fn has_own_sky(dom: &Dom, lighting: InstanceId) -> bool {
    dom.children(lighting)
        .iter()
        .copied()
        .find(|&c| dom.class_name(c) == "Sky")
        .is_some_and(|sky| {
            SKYBOX
                .iter()
                .zip(DEFAULT_SKYBOX)
                .any(|(names, default)| content_url(dom, sky, &[names.0, names.1]) != default)
        })
}

pub(super) fn air(dom: &Dom, lighting: InstanceId) -> Option<Air> {
    let id = *dom
        .children(lighting)
        .iter()
        .find(|&&c| dom.class_name(c) == "Atmosphere")?;
    let number = |name, max: f32| {
        dom.float_property(id, name)
            .filter(|v| v.is_finite())
            .map_or(0.0, |v| v.clamp(0.0, max))
    };
    let color = |name| {
        dom.color3_property(id, name)
            .map_or([0.0; 3], Color3::to_array)
    };
    Some(Air {
        density: number("Density", 1.0),
        offset: number("Offset", 1.0),
        haze: number("Haze", 10.0),
        glare: number("Glare", 10.0),
        color: color("Color"),
        decay: color("Decay"),
        start: number("StartDistance", 100_000.0),
    })
}

pub(super) fn has_plain_default_sky(dom: &Dom, lighting: InstanceId) -> bool {
    !has_own_sky(dom, lighting)
}

const DUSK_END: f32 = 18.0 + 1.0 / 3.0;

pub(super) fn sky_tint(hours: f32, sky_diffuse: f32) -> SkyTint {
    const LOW: [(f32, [f32; 3]); 13] = [
        (0.0, [0.095, 0.095, 0.095]),
        (3.0, [0.2, 0.2, 0.2]),
        (4.0, [0.21, 0.214, 0.28]),
        (5.0, [0.336, 0.27, 0.293]),
        (5.5, [0.4, 0.3, 0.295]),
        (6.0, [0.3, 0.2, 0.298]),
        (6.5, [1.0; 3]),
        (17.5, [1.0; 3]),
        (18.0, [0.4, 0.3, 0.202]),
        (DUSK_END, [0.298, 0.2, 0.298]),
        (20.0, [0.298, 0.2, 0.298]),
        (21.0, [0.2, 0.2, 0.2]),
        (24.0, [0.095, 0.095, 0.095]),
    ];
    const HIGH: [(f32, [f32; 3]); 12] = [
        (0.0, [0.195, 0.195, 0.195]),
        (3.0, [0.126, 0.126, 0.126]),
        (4.0, [0.1, 0.1, 0.095]),
        (5.0, [0.17, 0.173, 0.202]),
        (5.5, [0.302, 0.253, 0.11]),
        (6.0, [0.298, 0.249, 0.105]),
        (6.5, [1.0; 3]),
        (17.5, [1.0; 3]),
        (18.0, [0.498, 0.298, 0.152]),
        (DUSK_END, [0.1, 0.105, 0.1]),
        (20.0, [0.13, 0.13, 0.13]),
        (24.0, [0.195, 0.195, 0.195]),
    ];
    const LOW_ALONE: [(f32, [f32; 3]); 13] = [
        (0.0, [0.0; 3]),
        (3.0, [0.0; 3]),
        (4.0, [0.193, 0.19, 0.261]),
        (5.0, [0.314, 0.264, 0.297]),
        (5.5, [0.4, 0.3, 0.295]),
        (6.0, [0.3, 0.2, 0.298]),
        (6.5, [1.0; 3]),
        (17.5, [1.0; 3]),
        (18.0, [0.4, 0.3, 0.202]),
        (DUSK_END, [0.264, 0.182, 0.276]),
        (20.0, [0.264, 0.182, 0.276]),
        (21.0, [0.0; 3]),
        (24.0, [0.0; 3]),
    ];
    const HIGH_ALONE: [(f32, [f32; 3]); 11] = [
        (0.0, [0.0; 3]),
        (4.5, [0.0; 3]),
        (5.0, [0.0, 0.044, 0.092]),
        (5.25, [0.129, 0.104, 0.0]),
        (5.5, [0.189, 0.152, 0.0]),
        (6.0, [0.2, 0.156, 0.0]),
        (6.5, [1.0; 3]),
        (17.5, [1.0; 3]),
        (18.0, [0.398, 0.204, 0.038]),
        (DUSK_END, [0.0; 3]),
        (24.0, [0.0; 3]),
    ];
    let mixed = |alone: [f32; 3], lit: [f32; 3]| {
        std::array::from_fn(|i| (alone[i] + (lit[i] - alone[i]) * sky_diffuse).powi(2))
    };
    SkyTint {
        low: mixed(at_hour(&LOW_ALONE, hours), at_hour(&LOW, hours)),
        high: mixed(at_hour(&HIGH_ALONE, hours), at_hour(&HIGH, hours)),
    }
}

fn moon_brightness(hours: f32) -> f32 {
    const TABLE: [(f32, [f32; 1]); 9] = [
        (0.0, [0.445]),
        (3.0, [0.481]),
        (5.0, [0.46]),
        (5.5, [0.42]),
        (6.0, [0.42]),
        (6.5, [0.05]),
        (17.5, [0.05]),
        (DUSK_END, [0.494]),
        (24.0, [0.445]),
    ];
    at_hour(&TABLE, hours)[0]
}

fn star_opacity(hours: f32) -> f32 {
    let from_noon = (hours.rem_euclid(24.0) - 12.0).abs();
    match from_noon {
        h if h > 6.82 => 1.0,
        h if h > 5.65 => 0.37,
        h if h > 4.5 => 0.25,
        _ => 0.0,
    }
}

fn star_count(dom: &Dom, sky: InstanceId) -> i32 {
    let count = dom
        .property_id(sky, "StarCount")
        .and_then(|id| dom.property(sky, id));
    match count {
        Some(Value::Int32(count)) => count,
        _ => DEFAULT_STARS,
    }
}

enum Faces {
    /// All loaded: their images, average colors and light.
    Ready(Vec<ImageHash>, Vec<[f32; 3]>, Vec<[[f32; 3]; 5]>),
    Loading,
    /// One will never load.
    Failed,
}

fn irradiance(lobes: &[[[f32; 3]; 5]]) -> [[f32; 3]; 6] {
    let axes = [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ];
    axes.map(|axis| {
        let mut light = [0.0; 3];
        for (lobes, (facing, right, up)) in lobes.iter().zip(SKYBOX_FACES) {
            let towards = [facing, right, -right, up, -up];
            if let Some(i) = towards.iter().position(|&t| t.dot(axis) > 0.5) {
                for (sum, c) in light.iter_mut().zip(lobes[i]) {
                    *sum += c;
                }
            }
        }
        light
    })
}

impl SceneCache {
    /// Add the place's skybox to `l`: its Sky's, or the default sky without
    /// one or until all six of its images are there, as Studio draws a Sky
    /// with an image that won't load
    /// (docs/behavior/lighting/sky.md#a-sky-that-wont-load). The images are
    /// drawn behind everything and reflected by parts, and the plain sky
    /// colors become their averages (the Up image above, the four sides at
    /// the horizon, the Down image below). `SkyboxOrientation` isn't drawn
    /// yet.
    pub(super) fn sky(&mut self, dom: &Dom, l: &mut Lighting) {
        let lighting = dom.find_service("Lighting");
        let sky = lighting.and_then(|id| {
            dom.children(id)
                .iter()
                .copied()
                .find(|&c| dom.class_name(c) == "Sky")
        });
        let place = sky.map(|sky| SKYBOX.map(|names| content_url(dom, sky, &[names.0, names.1])));
        let (faces, own) = match place.map(|urls| self.sky_faces(&urls)) {
            Some(ready @ Faces::Ready(..)) => (ready, true),
            _ => (self.sky_faces(&DEFAULT_SKYBOX.map(str::to_owned)), false),
        };
        if let Some(lighting) = lighting {
            self.celestial_bodies(dom, lighting, sky, l);
        }
        let Faces::Ready(hashes, averages, lobes) = faces else {
            return;
        };
        let mean = |faces: &[[f32; 3]]| {
            let n = faces.len() as f32;
            [0, 1, 2].map(|i| faces.iter().map(|f| f[i]).sum::<f32>() / n)
        };
        l.sky_top = averages[0];
        l.sky_horizon = mean(&averages[1..5]);
        l.sky_bottom = averages[5];
        l.sky_irradiance = Some(irradiance(&lobes));
        l.skybox = hashes.try_into().ok();
        l.own_sky = own && lighting.is_some_and(|id| has_own_sky(dom, id));
    }

    fn celestial_bodies(
        &mut self,
        dom: &Dom,
        lighting: InstanceId,
        sky: Option<InstanceId>,
        l: &mut Lighting,
    ) {
        (l.sun_disc, l.moon, l.stars) = (None, None, Stars::default());
        if sky.and_then(|sky| dom.bool_property(sky, "CelestialBodiesShown")) == Some(false) {
            return;
        }
        let hours = dom.clock(lighting).hours() as f32;
        let sun = dom.sun_direction(lighting);
        if sun.y > 0.0 {
            let texture = ["SunTextureContent", "SunTextureId"];
            l.sun_disc = self.disc(dom, sky, texture, DEFAULT_SUN, ("SunAngularSize", 21.0));
        }
        let texture = ["MoonTextureContent", "MoonTextureId"];
        l.moon = self
            .disc(dom, sky, texture, DEFAULT_MOON, ("MoonAngularSize", 11.0))
            .map(|(image, degrees)| Moon {
                image,
                degrees,
                direction: rook_types::moon_direction(sun),
                brightness: moon_brightness(hours),
            });
        let count = sky.map_or(DEFAULT_STARS, |sky| star_count(dom, sky));
        l.stars = Stars {
            count: count.clamp(0, 5000) as u32,
            opacity: star_opacity(hours),
        };
    }

    fn disc(
        &mut self,
        dom: &Dom,
        sky: Option<InstanceId>,
        texture: [&str; 2],
        default: &str,
        (size, unset): (&str, f32),
    ) -> Option<(ImageHash, f32)> {
        let size = sky
            .and_then(|sky| dom.float_property(sky, size))
            .unwrap_or(unset);
        if size.is_nan() || size <= 0.0 {
            return None;
        }
        let url = sky.map_or_else(|| default.to_owned(), |sky| content_url(dom, sky, &texture));
        let r = ContentRef::parse(&url)?;
        match self.files.state(&r, Want::Image, 0.0) {
            FileState::Loaded(hash) => {
                self.images.info(ImageHash(hash))?;
                Some((ImageHash(hash), size.min(60.0)))
            }
            FileState::Loading => {
                self.sky_files.insert((r, Want::Image));
                None
            }
            FileState::Failed => None,
        }
    }

    fn sky_faces(&mut self, urls: &[String; 6]) -> Faces {
        let mut averages = Vec::new();
        let mut lobes = Vec::new();
        let mut hashes = Vec::new();
        let mut loading = false;
        for url in urls {
            let Some(r) = ContentRef::parse(url) else {
                return Faces::Failed;
            };
            // The sky is all around the camera: first.
            let state = self.files.state(&r, Want::Image, 0.0);
            let key = (r, Want::Image);
            match state {
                FileState::Loaded(hash) => {
                    let Some(image) = self.images.info(ImageHash(hash)) else {
                        loading = true;
                        continue;
                    };
                    averages.push(image.average);
                    lobes.push(image.lobes);
                    hashes.push(ImageHash(hash));
                }
                FileState::Loading => {
                    // All six are asked for at once.
                    self.sky_files.insert(key);
                    loading = true;
                }
                FileState::Failed => return Faces::Failed,
            }
        }
        if loading {
            Faces::Loading
        } else {
            Faces::Ready(hashes, averages, lobes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACES: [&str; 6] = [
        "rbxassetid://1",
        "rbxassetid://2",
        "rbxassetid://3",
        "rbxassetid://4",
        "rbxassetid://5",
        "rbxassetid://6",
    ];

    /// A 1 x 1 BMP of one gray.
    fn image(gray: u8) -> Vec<u8> {
        let mut bmp = b"BM".to_vec();
        for word in [58u32, 0, 54, 40, 1, 1] {
            bmp.extend(word.to_le_bytes());
        }
        bmp.extend([1, 0, 24, 0]);
        bmp.extend([0u8; 24]);
        bmp.extend([gray, gray, gray, 0]);
        bmp
    }

    /// A cache for a place whose Sky names `faces`, with the default sky
    /// (gray 200) in a content folder, and those of [`FACES`] that `have`
    /// says exist, as gray 100, as overrides.
    #[expect(
        clippy::disallowed_methods,
        reason = "tests set up files on the machine running them"
    )]
    fn place_with_sky(name: &str, have: &[&str]) -> (Dom, SceneCache) {
        let dir = std::env::temp_dir().join(format!("rook-sky-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sky_dir = dir.join("folder/textures/sky");
        std::fs::create_dir_all(&sky_dir).unwrap();
        std::fs::create_dir_all(dir.join("overrides")).unwrap();
        for url in DEFAULT_SKYBOX {
            let file = url.rsplit('/').next().unwrap();
            std::fs::write(sky_dir.join(file), image(200)).unwrap();
        }
        for url in have {
            let id = url.rsplit('/').next().unwrap();
            std::fs::write(dir.join("overrides").join(format!("{id}.bmp")), image(100)).unwrap();
        }
        let mut dom = Dom::new();
        let lighting = dom.get_service("Lighting").unwrap();
        let sky = dom.create_by_name("Sky").unwrap();
        dom.set_parent(sky, Some(lighting)).unwrap();
        for ((name, _), url) in SKYBOX.iter().zip(FACES) {
            let content = rook_types::Content::from_uri(url.to_owned());
            dom.set_property_by_name(sky, name, Value::Content(content))
                .unwrap();
        }
        let mut config = rook_content::Config::empty();
        config.folders = vec![dir.join("folder")];
        config.overrides_dir = Some(dir.join("overrides"));
        let content = Arc::new(Resolver::new(config));
        let cache = SceneCache::new(&dom, Floors::default(), content, glam::Vec3::ZERO);
        (dom, cache)
    }

    /// The gray the scene's sky came out at the top, once loading settles.
    fn settled_gray(dom: &Dom, cache: &mut SceneCache) -> f32 {
        // A failed place sky asks for the default one, so twice.
        cache.poll_files(dom, true);
        cache.poll_files(dom, true);
        assert!(cache.scene.lighting.skybox.is_some());
        cache.scene.lighting.sky_top[0]
    }

    #[test]
    fn a_sky_with_all_its_images_draws_them() {
        let (dom, mut cache) = place_with_sky("whole", &FACES);
        assert!((settled_gray(&dom, &mut cache) - 100.0 / 255.0).abs() < 0.01);
        assert!(cache.scene.lighting.own_sky);
        let light = (100.0_f32 / 255.0).powi(2);
        for side in cache.scene.lighting.sky_irradiance.unwrap() {
            assert!((side[0] - light).abs() < 0.02 * light);
        }
    }

    #[test]
    fn the_sun_disc_is_the_skys_own_texture_while_it_is_up() {
        let (mut dom, mut cache) = place_with_sky("sun", &FACES);
        let lighting = dom.find_service("Lighting").unwrap();
        let sky = dom.children(lighting)[0];
        let content = rook_types::Content::from_uri(FACES[0].to_owned());
        dom.set_property_by_name(sky, "SunTextureContent", Value::Content(content))
            .unwrap();
        dom.set_property_by_name(sky, "SunAngularSize", Value::Float32(11.0))
            .unwrap();
        cache.scene.lighting = super::super::lighting(&dom);
        let mut l = cache.scene.lighting;
        cache.sky(&dom, &mut l);
        cache.poll_files(&dom, true);
        cache.sky(&dom, &mut l);
        assert_eq!(l.sun_disc.map(|(_, size)| size), Some(11.0));
        dom.set_property_by_name(sky, "CelestialBodiesShown", Value::Bool(false))
            .unwrap();
        cache.sky(&dom, &mut l);
        assert_eq!(l.sun_disc, None);
    }

    #[test]
    fn the_moon_and_the_stars_are_the_skys_own_and_hide_with_the_sun() {
        let (mut dom, mut cache) = place_with_sky("moon", &FACES);
        let lighting = dom.find_service("Lighting").unwrap();
        let sky = dom.children(lighting)[0];
        let content = rook_types::Content::from_uri(FACES[0].to_owned());
        for (name, value) in [
            ("MoonTextureContent", Value::Content(content)),
            ("MoonAngularSize", Value::Float32(30.0)),
            ("StarCount", Value::Int32(500)),
        ] {
            dom.set_property_by_name(sky, name, value).unwrap();
        }
        dom.set_property_by_name(lighting, "TimeOfDay", Value::String("00:00:00".into()))
            .unwrap();
        let mut l = super::super::lighting(&dom);
        cache.sky(&dom, &mut l);
        cache.poll_files(&dom, true);
        cache.sky(&dom, &mut l);
        let moon = l.moon.unwrap();
        assert_eq!(moon.degrees, 30.0);
        assert!(moon.direction.y > 0.9);
        assert_eq!((l.stars.count, l.stars.opacity), (500, 1.0));
        dom.set_property_by_name(sky, "CelestialBodiesShown", Value::Bool(false))
            .unwrap();
        cache.sky(&dom, &mut l);
        assert_eq!((l.moon, l.stars), (None, Stars::default()));
    }

    /// Measured in Studio: one image that won't load gives the default sky
    /// on every side.
    #[test]
    fn a_sky_missing_an_image_draws_the_default_sky() {
        let (dom, mut cache) = place_with_sky("missing", &FACES[1..]);
        assert!((settled_gray(&dom, &mut cache) - 200.0 / 255.0).abs() < 0.01);
        assert!(!cache.scene.lighting.own_sky);
    }

    #[test]
    fn the_sky_tint_follows_studio_over_the_day() {
        let measured = [
            (0.0, [0.009, 0.009, 0.009], [0.038, 0.038, 0.038]),
            (4.5, [0.075, 0.058, 0.084], [0.018, 0.018, 0.022]),
            (5.7, [0.13, 0.068, 0.09], [0.091, 0.063, 0.011]),
            (6.25, [0.426, 0.363, 0.427], [0.427, 0.395, 0.313]),
            (6.6, [1.0; 3], [1.0; 3]),
            (17.4, [1.0; 3], [1.0; 3]),
            (17.8, [0.419, 0.341, 0.277], [0.486, 0.341, 0.241]),
            (18.2, [0.116, 0.059, 0.067], [0.069, 0.033, 0.015]),
            (19.0, [0.089, 0.04, 0.089], [0.011, 0.012, 0.012]),
            (20.5, [0.061, 0.04, 0.063], [0.02, 0.02, 0.02]),
            (23.0, [0.017, 0.017, 0.017], [0.033, 0.033, 0.033]),
        ];
        for (hours, low, high) in measured {
            let tint = sky_tint(hours, 1.0);
            for (ours, studio) in [(tint.low, low), (tint.high, high)] {
                for c in 0..3 {
                    let off = (ours[c].sqrt() - f32::sqrt(studio[c])).abs();
                    assert!(off < 0.02, "{hours}: {ours:?} for {studio:?}");
                }
            }
        }
        assert_eq!(sky_tint(38.0, 1.0), SkyTint::DAY);
    }

    #[test]
    fn a_night_sky_shows_only_as_much_as_the_sky_lights() {
        for hours in [0.0, 2.0, 22.0] {
            assert_eq!(sky_tint(hours, 0.0), SkyTint::even([0.0; 3]));
            let (half, full) = (sky_tint(hours, 0.5), sky_tint(hours, 1.0));
            assert!((half.high[0] * 4.0 - full.high[0]).abs() < 1e-6);
        }
        assert_eq!(sky_tint(12.0, 0.0), SkyTint::DAY);
        assert!(light_at(0.0, 1.0)[0] > 3.0 * light_at(0.0, 0.0)[0]);
        assert_eq!(light_at(12.0, 0.0), light_at(12.0, 1.0));
    }
}
