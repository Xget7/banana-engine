use crate::types::{err, located};
use std::sync::LazyLock;

use mlua::{
    Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods, UserDataRef,
    Value as LuaValue,
};
use rbx_types::BrickColor;
use rook_types::Color3;

use crate::runtime::ctx::args::{Num, borrow_clone, cast_error, number_of, type_name};
use crate::types::fmt_g;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LColor3(pub Color3);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LBrickColor(pub BrickColor);

impl UserData for LColor3 {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "Color3");
        for name in ["R", "r"] {
            f.add_field_method_get(name, |_, t| Ok(t.0.r));
        }
        for name in ["G", "g"] {
            f.add_field_method_get(name, |_, t| Ok(t.0.g));
        }
        for name in ["B", "b"] {
            f.add_field_method_get(name, |_, t| Ok(t.0.b));
        }
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        crate::types::members::add_unknown(m, "Color3", crate::types::members::Wording::Plain);
        for name in ["Lerp", "lerp"] {
            m.add_method(name, |_, t, (o, a): (UserDataRef<LColor3>, LuaValue)| {
                let alpha = match &a {
                    LuaValue::Boolean(b) => f64::from(*b),
                    v => number_of(v).ok_or_else(|| err(cast_error(v, "float").0))?,
                };
                Ok(LColor3(t.0.lerp(o.0, alpha as f32)))
            });
        }
        m.add_method("GetLuminance", |_, t, ()| Ok(luminance(t.0)));
        m.add_method("GetContrastRatio", |lua, t, args: MultiValue| {
            let other = color_argument(lua, args.front(), 2)?;
            Ok(contrast_ratio(t.0, other))
        });
        m.add_method("GetContrastingColor", |lua, t, args: MultiValue| {
            let mut choices = Vec::with_capacity(args.len());
            for (i, value) in args.iter().enumerate() {
                choices.push(color_argument(lua, Some(value), i + 2)?);
            }
            if choices.is_empty() {
                choices = vec![Color3::new(0.0, 0.0, 0.0), Color3::new(1.0, 1.0, 1.0)];
            }
            let mut best = choices[0];
            for &choice in &choices[1..] {
                if contrast_ratio(t.0, choice) > contrast_ratio(t.0, best) {
                    best = choice;
                }
            }
            Ok(LColor3(best))
        });
        m.add_method("ToHSV", |_, t, ()| Ok(t.0.to_hsv()));
        m.add_method("ToHex", |_, t, ()| {
            let (r, g, b) = t.0.to_rgb();
            Ok(format!("{r:02x}{g:02x}{b:02x}"))
        });
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<LColor3>| {
            Ok(t.0 == o.0)
        });
        m.add_meta_method(MetaMethod::ToString, |_, t, ()| {
            Ok(format!(
                "{}, {}, {}",
                fmt_g(f64::from(t.0.r), 6),
                fmt_g(f64::from(t.0.g), 6),
                fmt_g(f64::from(t.0.b), 6)
            ))
        });
    }
}

fn color_argument(lua: &Lua, value: Option<&LuaValue>, at: usize) -> mlua::Result<Color3> {
    if let Some(LuaValue::UserData(u)) = value
        && let Some(color) = borrow_clone::<LColor3>(u)
    {
        return Ok(color.0);
    }
    Err(err(located(
        lua,
        match value {
            Some(got) => format!(
                "invalid argument #{at} (Color3 expected, got {})",
                type_name(got)
            ),
            None => format!("missing argument #{at} (Color3 expected)"),
        },
    )))
}

fn luminance(color: Color3) -> f32 {
    let linear = |channel: f32| {
        let channel = if channel.is_nan() {
            0.0
        } else {
            channel.clamp(0.0, 1.0)
        };
        if channel <= 0.040_45 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

fn contrast_ratio(a: Color3, b: Color3) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Every BrickColor, in number order.
static ALL_BRICK_COLORS: LazyLock<Vec<BrickColor>> =
    LazyLock::new(|| (0..=1100u16).filter_map(BrickColor::from_number).collect());

pub(crate) fn closest_brick_color(c: Color3) -> BrickColor {
    const BYTE: f32 = 1.0 / 255.0;
    let mut closest = by_number(DEFAULT_BRICK_COLOR);
    let mut least = f32::INFINITY;
    for &brick in ALL_BRICK_COLORS.iter() {
        let x = brick.to_color3uint8();
        let off = |byte: u8, part: f32| (f32::from(byte) * BYTE - part).abs();
        let distance = off(x.r, c.r) + off(x.g, c.g) + off(x.b, c.b);
        if distance < least {
            (closest, least) = (brick, distance);
        }
    }
    closest
}

/// Medium stone gray, what unknown names and numbers fall back to.
const DEFAULT_BRICK_COLOR: u16 = 194;

fn by_number(n: u16) -> BrickColor {
    BrickColor::from_number(n)
        .unwrap_or_else(|| BrickColor::from_number(DEFAULT_BRICK_COLOR).expect("194 exists"))
}

fn brick_new(lua: &Lua, args: MultiValue, name: &str) -> mlua::Result<LBrickColor> {
    let args = args.into_vec();
    let bc = match args.as_slice() {
        [LuaValue::UserData(u)] if let Some(c) = borrow_clone::<LColor3>(u) => {
            closest_brick_color(c.0)
        }
        [one] => match (number_of(one), one) {
            (Some(n), _) => by_number(n as u16),
            (None, LuaValue::String(name)) => BrickColor::from_name(&name.to_string_lossy())
                .unwrap_or_else(|| by_number(DEFAULT_BRICK_COLOR)),
            _ => {
                return Err(err(located(
                    lua,
                    format!(
                        "invalid argument #1 to '{name}' (Color3 expected, got {})",
                        type_name(one)
                    ),
                )));
            }
        },
        parts => {
            let part = |i: usize| parts.get(i).and_then(number_of).unwrap_or(0.0) as f32;
            closest_brick_color(Color3::new(part(0), part(1), part(2)))
        }
    };
    Ok(LBrickColor(bc))
}

impl UserData for LBrickColor {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "BrickColor");
        for name in ["Name", "name"] {
            f.add_field_method_get(name, |_, t| Ok(t.0.to_string()));
        }
        for name in ["Number", "number"] {
            f.add_field_method_get(name, |_, t| Ok(t.0 as u16));
        }
        f.add_field_method_get("Color", |_, t| Ok(LColor3(Color3::from(t.0))));
        f.add_field_method_get("r", |_, t| Ok(Color3::from(t.0).r));
        f.add_field_method_get("g", |_, t| Ok(Color3::from(t.0).g));
        f.add_field_method_get("b", |_, t| Ok(Color3::from(t.0).b));
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        crate::types::members::add_unknown(m, "BrickColor", crate::types::members::Wording::Quoted);
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<LBrickColor>| {
            Ok(t.0 == o.0)
        });
        m.add_meta_method(MetaMethod::ToString, |_, t, ()| Ok(t.0.to_string()));
    }
}

fn random_brick(lua: &Lua, _: MultiValue) -> mlua::Result<LBrickColor> {
    let math: mlua::Table = lua.globals().get("math")?;
    let random: mlua::Function = math.get("random")?;
    let i: usize = random.call(ALL_BRICK_COLORS.len())?;
    Ok(LBrickColor(ALL_BRICK_COLORS[i.saturating_sub(1)]))
}

const PALETTE: [u16; 128] = [
    141, 301, 107, 26, 1012, 303, 1011, 304, 28, 1018, 302, 305, 306, 307, 308, 1021, 309, 310,
    1019, 135, 102, 23, 1010, 312, 313, 37, 1022, 1020, 1027, 311, 315, 1023, 1031, 316, 151, 317,
    318, 319, 1024, 314, 1013, 1006, 321, 322, 104, 1008, 119, 323, 324, 325, 320, 11, 1026, 1016,
    1032, 1015, 327, 1005, 1009, 29, 328, 1028, 208, 45, 329, 330, 331, 1004, 21, 332, 333, 24,
    334, 226, 1029, 335, 336, 342, 343, 338, 1007, 339, 133, 106, 340, 341, 1001, 1, 9, 1025, 337,
    344, 345, 1014, 105, 346, 347, 348, 349, 1030, 125, 101, 350, 192, 351, 352, 353, 354, 1002, 5,
    18, 217, 355, 356, 153, 357, 358, 359, 360, 38, 361, 362, 199, 194, 363, 364, 365, 1003,
];

#[expect(
    clippy::needless_pass_by_value,
    reason = "Luau calls it through mlua, which hands it over"
)]
fn from_palette(_: &Lua, index: LuaValue) -> mlua::Result<LBrickColor> {
    let number = match &index {
        LuaValue::Nil => return Err(err("Argument 1 missing or nil")),
        LuaValue::Boolean(b) => f64::from(*b),
        v => number_of(v).ok_or_else(|| err(cast_error(v, "int").0))?,
    };
    let at = number.round() as i32;
    let Some(&brick) = usize::try_from(at).ok().and_then(|i| PALETTE.get(i)) else {
        return Err(err(format!("palette index out of bounds ({at})")));
    };
    Ok(LBrickColor(by_number(brick)))
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let c3 = lua.create_table()?;
    c3.set(
        "new",
        lua.create_function(|_, (r, g, b): (Num, Num, Num)| {
            Ok(LColor3(Color3::new(r.f32(), g.f32(), b.f32())))
        })?,
    )?;
    c3.set(
        "fromRGB",
        lua.create_function(|_, (r, g, b): (Num, Num, Num)| {
            let c = |x: Num| (x.0 / 255.0) as f32;
            Ok(LColor3(Color3::new(c(r), c(g), c(b))))
        })?,
    )?;
    c3.set(
        "fromHSV",
        lua.create_function(|_, (h, s, v): (Num, Num, Num)| {
            Ok(LColor3(Color3::from_hsv(h.f32(), s.f32(), v.f32())))
        })?,
    )?;
    c3.set(
        "toHSV",
        lua.create_function(|_, c: UserDataRef<LColor3>| Ok(c.0.to_hsv()))?,
    )?;
    c3.set(
        "fromHex",
        lua.create_function(|_, hex: String| {
            let h = hex.trim_start_matches('#');
            let full = match h.len() {
                3 => h.chars().flat_map(|c| [c, c]).collect(),
                6 => h.to_owned(),
                _ => {
                    return Err(err("Unable to convert characters to hex value"));
                }
            };
            let n = u32::from_str_radix(&full, 16)
                .map_err(|_| err("Unable to convert characters to hex value"))?;
            Ok(LColor3(Color3::from_rgb(
                (n >> 16) as u8,
                (n >> 8) as u8,
                n as u8,
            )))
        })?,
    )?;
    lua.globals().set("Color3", c3)?;

    let bc = lua.create_table()?;
    for name in ["new", "New"] {
        bc.set(
            name,
            lua.create_function(move |lua, args| brick_new(lua, args, name))?,
        )?;
    }
    bc.set("palette", lua.create_function(from_palette)?)?;
    for (name, number) in [
        ("White", 1),
        ("Gray", 194),
        ("DarkGray", 199),
        ("Black", 26),
        ("Red", 21),
        ("Yellow", 24),
        ("Green", 28),
        ("Blue", 23),
    ] {
        bc.set(
            name,
            lua.create_function(move |_, ()| Ok(LBrickColor(by_number(number))))?,
        )?;
    }
    for name in ["random", "Random"] {
        bc.set(name, lua.create_function(random_brick)?)?;
    }
    lua.globals().set("BrickColor", bc)?;
    Ok(())
}
