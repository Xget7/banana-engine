use crate::types::{err, wrong_first};
use std::sync::LazyLock;

use mlua::{
    Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods, UserDataRef,
    Value as LuaValue,
};
use rbx_types::BrickColor;
use rook_types::Color3;

use crate::runtime::ctx::args::{Num, borrow_clone, cast_error, number_of};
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

fn brick_new(lua: &Lua, args: MultiValue) -> mlua::Result<LBrickColor> {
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
                return Err(wrong_first(lua, "Color3", one));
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
    bc.set("new", lua.create_function(brick_new)?)?;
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
    bc.set(
        "random",
        lua.create_function(|lua, ()| {
            let math: mlua::Table = lua.globals().get("math")?;
            let random: mlua::Function = math.get("random")?;
            let i: usize = random.call(ALL_BRICK_COLORS.len())?;
            Ok(LBrickColor(ALL_BRICK_COLORS[i.saturating_sub(1)]))
        })?,
    )?;
    lua.globals().set("BrickColor", bc)?;
    Ok(())
}
