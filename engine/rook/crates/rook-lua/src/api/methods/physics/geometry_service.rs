//! GeometryService's offline fragment-site generation (BE-187): the
//! jittered grid published as the Luau replacement for
//! `GenerateFragmentSites`, over a part's box. The CSG operations stay
//! unimplemented until a real boolean mesh kernel exists.

use glam::{DVec3, Vec3};
use mlua::{Lua, Value as LuaValue, Vector};
use rook_types::CFrame;

use super::RawMethod;
use crate::runtime::ctx::args::{Args, cast_name, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::MessageType;
use crate::types::random::LRandom;

const MAX_SITES: f64 = 1_000_000.0;
const INNER_JITTER: f64 = 0.5;
const OUTER_JITTER: f64 = 0.433_012_7;

#[derive(Debug, Clone, Copy, Default)]
struct Options {
    site_spacing: Option<f64>,
    origin: Option<DVec3>,
    radius: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Sites {
    localized: bool,
    outside: Vec<Vec3>,
    rest: Vec<Vec3>,
}

fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

fn warn(lua: &Lua, message: &str) {
    with_world(lua, |w| {
        w.push_log(MessageType::Warning, message.to_owned());
    });
}

fn number_field(t: &mlua::Table, key: &str) -> ApiResult<Option<f64>> {
    let value: LuaValue = t.raw_get(key)?;
    if value.is_nil() {
        return Ok(None);
    }
    number_of(&value)
        .map(Some)
        .ok_or_else(|| ScriptError(format!("Unable to cast {} to double", cast_name(&value))))
}

fn origin_field(t: &mlua::Table) -> ApiResult<Option<DVec3>> {
    let value: LuaValue = t.raw_get("Origin")?;
    match value {
        LuaValue::Nil => Ok(None),
        LuaValue::Vector(v) => Ok(Some(DVec3::new(
            f64::from(v.x()),
            f64::from(v.y()),
            f64::from(v.z()),
        ))),
        v => Err(ScriptError(format!(
            "Unable to cast {} to Vector3",
            cast_name(&v)
        ))),
    }
}

fn read_options(a: &Args) -> ApiResult<Options> {
    let LuaValue::Table(t) = a.get(1) else {
        if a.get(1).is_nil() {
            return Ok(Options::default());
        }
        return Err(a.wrong(1, "table"));
    };
    let options = Options {
        site_spacing: number_field(t, "SiteSpacing")?,
        origin: origin_field(t)?,
        radius: number_field(t, "Radius")?,
    };
    if let Some(spacing) = options.site_spacing
        && (!spacing.is_finite() || spacing <= 0.0)
    {
        return Err(ScriptError("SiteSpacing must be a positive number".into()));
    }
    if let Some(radius) = options.radius
        && (!radius.is_finite() || radius <= 0.0)
    {
        return Err(ScriptError("Radius must be a positive number".into()));
    }
    Ok(options)
}

fn generate(
    center: CFrame,
    size: Vec3,
    options: Options,
    rng: &mut LRandom,
) -> Result<Sites, ScriptError> {
    let localized = options.radius.is_some();
    let radius = options.radius.unwrap_or(0.0);
    let origin = options.origin.unwrap_or(DVec3::ZERO);
    let size = size.as_dvec3();
    let spacing = match options.site_spacing {
        Some(spacing) => spacing,
        None if localized => radius * 0.5,
        None => (size.x * size.y * size.z / 5.0).cbrt(),
    };
    if !spacing.is_finite() || spacing <= 0.0 {
        return Err(ScriptError(
            "the part's size gives no fragment site spacing".into(),
        ));
    }
    let dimensions = if localized {
        let side = (radius * 2.0 / spacing).ceil() + 3.0;
        DVec3::splat(side)
    } else {
        DVec3::new(
            (size.x / spacing).ceil(),
            (size.y / spacing).ceil(),
            (size.z / spacing).ceil(),
        )
    };
    if dimensions.min_element() < 0.0 || !dimensions.is_finite() {
        return Err(ScriptError("invalid fragment site grid".into()));
    }
    let total = dimensions.x * dimensions.y * dimensions.z;
    if total > MAX_SITES {
        return Err(ScriptError("too many fragment sites for one call".into()));
    }
    let local_center = if localized {
        center.point_to_object_space(rook_types::Vector3(origin.as_vec3()))
    } else {
        rook_types::Vector3::ZERO
    };
    let local_center = DVec3::new(
        f64::from(local_center.x()),
        f64::from(local_center.y()),
        f64::from(local_center.z()),
    );
    let total_grid = dimensions * spacing;
    let start = local_center - total_grid * 0.5 + DVec3::splat(spacing * 0.5);
    let inner_jitter = spacing * INNER_JITTER;
    let outer_jitter = (spacing * OUTER_JITTER).min(inner_jitter);
    let (nx, ny, nz) = (
        dimensions.x as u32,
        dimensions.y as u32,
        dimensions.z as u32,
    );
    let mut sites = Sites {
        localized,
        ..Sites::default()
    };
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let shell = x == 0 || x == nx - 1 || y == 0 || y == ny - 1 || z == 0 || z == nz - 1;
                let amount = if shell && localized {
                    outer_jitter
                } else {
                    inner_jitter
                };
                let jitter = DVec3::new(
                    (rng.next_f64() - 0.5) * 2.0 * amount,
                    (rng.next_f64() - 0.5) * 2.0 * amount,
                    (rng.next_f64() - 0.5) * 2.0 * amount,
                );
                let local =
                    start + DVec3::new(f64::from(x), f64::from(y), f64::from(z)) * spacing + jitter;
                let world = center
                    .point_to_world_space(rook_types::Vector3(local.as_vec3()))
                    .0;
                if localized {
                    let distance = (world.as_dvec3() - origin).length();
                    if distance < radius {
                        sites.rest.push(world);
                    } else {
                        sites.outside.push(world);
                    }
                } else {
                    sites.rest.push(world);
                }
            }
        }
    }
    Ok(sites)
}

fn vector(value: Vec3) -> LuaValue {
    LuaValue::Vector(Vector::new(value.x, value.y, value.z))
}

fn generate_fragment_sites(lua: &Lua, _: rook_dom::InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    let part = a.object_of(lua, 0, "BasePart")?.ok_or_else(|| {
        ScriptError("Parameter 1 must be BasePart in GenerateFragmentSites.".into())
    })?;
    let options = read_options(a)?;
    if options.origin.is_some() != options.radius.is_some() {
        warn(
            lua,
            "Either both origin and radius should be provided, or neither.",
        );
        return Outcome::ret(lua, lua.create_table()?);
    }
    let (center, size) = with_world(lua, |w| {
        (
            w.dom.cframe_property(part, "CFrame"),
            w.dom.vector3_property(part, "Size"),
        )
    });
    let (Some(center), Some(size)) = (center, size) else {
        return Err(ScriptError("the part has no CFrame or Size".into()));
    };
    let mut rng = LRandom::new(seed());
    let sites = generate(center, size, options, &mut rng)?;
    let out = lua.create_table()?;
    if sites.localized {
        let outside = lua.create_table()?;
        for (i, site) in sites.outside.iter().enumerate() {
            outside.raw_set(i + 1, vector(*site))?;
        }
        out.raw_set(1, outside)?;
        for (i, site) in sites.rest.iter().enumerate() {
            out.raw_set(i + 2, vector(*site))?;
        }
    } else {
        for (i, site) in sites.rest.iter().enumerate() {
            out.raw_set(i + 1, vector(*site))?;
        }
    }
    Outcome::ret(lua, out)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("GeometryService", "GenerateFragmentSites") => generate_fragment_sites,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> (CFrame, Vec3) {
        (CFrame::IDENTITY, Vec3::new(10.0, 10.0, 10.0))
    }

    #[test]
    fn default_spacing_makes_a_centered_grid() {
        let (center, size) = cube();
        let sites = generate(center, size, Options::default(), &mut LRandom::new(1)).unwrap();
        assert!(!sites.localized);
        assert_eq!(sites.rest.len(), 8);
        assert!(sites.outside.is_empty());
        for site in &sites.rest {
            assert!(site.abs().max_element() <= 6.0);
        }
    }

    #[test]
    fn spacing_sets_the_grid_counts() {
        let (center, size) = cube();
        let options = Options {
            site_spacing: Some(2.0),
            ..Options::default()
        };
        let sites = generate(center, size, options, &mut LRandom::new(2)).unwrap();
        assert_eq!(sites.rest.len(), 125);
    }

    #[test]
    fn localized_sites_split_around_the_radius() {
        let (center, size) = cube();
        let options = Options {
            site_spacing: Some(1.0),
            origin: Some(DVec3::ZERO),
            radius: Some(3.0),
        };
        let sites = generate(center, size, options, &mut LRandom::new(3)).unwrap();
        assert!(sites.localized);
        assert_eq!(sites.outside.len() + sites.rest.len(), 729);
        assert!(!sites.rest.is_empty());
        for site in &sites.rest {
            assert!(site.as_dvec3().length() < 3.0);
        }
        for site in &sites.outside {
            assert!(site.as_dvec3().length() >= 3.0);
        }
    }

    #[test]
    fn a_seed_repeats_and_another_differs() {
        let (center, size) = cube();
        let a = generate(center, size, Options::default(), &mut LRandom::new(4)).unwrap();
        let b = generate(center, size, Options::default(), &mut LRandom::new(4)).unwrap();
        let c = generate(center, size, Options::default(), &mut LRandom::new(5)).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn a_tiny_spacing_is_refused() {
        let (center, size) = cube();
        let options = Options {
            site_spacing: Some(1e-6),
            ..Options::default()
        };
        assert!(generate(center, size, options, &mut LRandom::new(6)).is_err());
    }
}
