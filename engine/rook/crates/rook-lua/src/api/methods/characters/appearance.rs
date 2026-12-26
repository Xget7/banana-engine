//! How characters look: a player's avatar from the `avatar` web domain
//! ([`crate::api::methods::web::requests`]) when it has an endpoint, else
//! Roblox's classic default look, and HumanoidDescriptions: body colors,
//! scales, and the assets worn (docs/behavior/characters/looks.md).

use crate::characters_area::AT;
use mlua::{Lua, MultiValue, Thread};
use rook_dom::{Dom, DomError, InstanceId};
use rook_physics::joints::{endpoints, frames};
use rook_types::{CFrame, Color3, Value, Vector3};
use rustc_hash::FxHashMap;
use serde_json::Value as Json;

use super::accessories::{self, head_weld};
use super::description_parts;
use super::dressing;
use super::player_rules::SpawnRules;
use super::rigs::RigType;
use super::worn::{self, Slot, Worn};
use crate::api::instance::push_instance;
use crate::api::methods::web::requests::{self as web, WebRequest};
use crate::api::methods::{mutate, ret_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::World;

#[derive(Debug, Clone, PartialEq)]
pub struct Avatar {
    /// The rig the player picked, used when the game lets players choose.
    pub rig: RigType,
    /// Head, torso, left arm, right arm, left leg, right leg.
    pub colors: [Color3; 6],
    pub scales: Scales,
    /// The assets it wears.
    pub worn: Worn,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scales {
    pub height: f32,
    pub width: f32,
    pub depth: f32,
    pub head: f32,
    /// How far parts blend from their own sizes toward Rthro's (`BodyTypeScale`).
    pub body_type: f32,
    /// How far that Rthro shape is slender rather than wide (`ProportionScale`).
    pub proportion: f32,
}

impl Scales {
    /// The rig file's own sizes.
    const UNSCALED: Self = Self {
        height: 1.0,
        width: 1.0,
        depth: 1.0,
        head: 1.0,
        body_type: 0.0,
        proportion: 0.0,
    };
}

impl Default for Scales {
    fn default() -> Self {
        Self {
            body_type: 0.3,
            proportion: 1.0,
            ..Self::UNSCALED
        }
    }
}

/// Each R15 part's size factor at `BodyTypeScale` 1, by its name without
/// Left or Right: with `ProportionScale` 0 (wide), then 1 (slender).
/// Factors between are bilinear in the two (Studio 0.744, measured to
/// within 1e-5).
const RTHRO: [(&str, [f32; 3], [f32; 3]); 9] = [
    ("Head", [0.942, 0.942, 0.942], [0.896289, 0.942, 0.896289]),
    (
        "UpperTorso",
        [1.033, 1.309, 1.14],
        [0.905346, 1.204232, 1.013333],
    ),
    (
        "LowerTorso",
        [1.033, 1.309, 1.14],
        [0.985687, 1.004605, 1.013333],
    ),
    (
        "UpperArm",
        [1.129, 1.342, 1.132],
        [1.003556, 1.207921, 1.006222],
    ),
    (
        "LowerArm",
        [1.129, 1.342, 1.132],
        [1.003556, 1.207921, 1.006222],
    ),
    ("Hand", [1.066, 1.174, 1.231], [0.947556, 1.174, 1.094222]),
    (
        "UpperLeg",
        [1.023, 1.506, 1.023],
        [0.976145, 1.40093, 0.909333],
    ),
    (
        "LowerLeg",
        [1.023, 1.506, 1.023],
        [0.976145, 1.300518, 0.909333],
    ),
    ("Foot", [1.079, 1.267, 1.129], [1.02958, 1.133274, 1.003556]),
];

/// BrickColor numbers of Roblox's classic default look: Bright yellow
/// head and arms, Bright blue torso, Br. yellowish green legs.
const DEFAULT_COLORS: [u16; 6] = [24, 23, 24, 24, 37, 37];

fn brick(number: u16) -> Color3 {
    rbx_types::BrickColor::from_number(number)
        .map(Color3::from)
        .unwrap_or_default()
}

impl Default for Avatar {
    fn default() -> Self {
        Self {
            rig: RigType::R15,
            colors: DEFAULT_COLORS.map(brick),
            scales: Scales::default(),
            worn: Worn::default(),
        }
    }
}

/// HumanoidDescription's and BodyColors' color properties, in
/// [`Avatar::colors`] order.
const DESCRIPTION_COLORS: [&str; 6] = [
    "HeadColor",
    "TorsoColor",
    "LeftArmColor",
    "RightArmColor",
    "LeftLegColor",
    "RightLegColor",
];

/// The parts each color paints, R6's names and R15's.
pub(super) const PAINTED: [&[&str]; 6] = [
    &["Head"],
    &["Torso", "UpperTorso", "LowerTorso"],
    &["Left Arm", "LeftUpperArm", "LeftLowerArm", "LeftHand"],
    &["Right Arm", "RightUpperArm", "RightLowerArm", "RightHand"],
    &["Left Leg", "LeftUpperLeg", "LeftLowerLeg", "LeftFoot"],
    &["Right Leg", "RightUpperLeg", "RightLowerLeg", "RightFoot"],
];

/// Read `avatar.roblox.com/v1/users/{id}/avatar`'s answer.
pub(super) fn from_json(json: &Json) -> Avatar {
    let colors = &json["bodyColors"];
    let id = |key: &str, default: u16| {
        colors[key]
            .as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .unwrap_or(default)
    };
    let keys = [
        "headColorId",
        "torsoColorId",
        "leftArmColorId",
        "rightArmColorId",
        "leftLegColorId",
        "rightLegColorId",
    ];
    let scales = if json["scales"].is_object() {
        &json["scales"]
    } else {
        &json["scale"]
    };
    let scale = |key: &str, default: f32| scales[key].as_f64().map_or(default, |v| v as f32);
    let defaults = Scales::default();
    Avatar {
        rig: match json["playerAvatarType"].as_str() {
            Some("R6") => RigType::R6,
            _ => RigType::R15,
        },
        colors: std::array::from_fn(|i| brick(id(keys[i], DEFAULT_COLORS[i]))),
        scales: Scales {
            height: scale("height", defaults.height),
            width: scale("width", defaults.width),
            depth: scale("depth", defaults.depth),
            head: scale("head", defaults.head),
            body_type: scale("bodyType", defaults.body_type),
            proportion: scale("proportion", defaults.proportion),
        },
        worn: Worn::from_json(&json["assets"]),
    }
}

/// Ask the `avatar` domain for `player`'s look, kept for its spawns; with
/// no endpoint, or `CanLoadCharacterAppearance` false (Confirmed:
/// creator-docs, the player then has the default look), it has the
/// default look at once. The look is `CharacterAppearanceId`'s, else
/// `UserId`'s (Confirmed: creator-docs Player.CharacterAppearanceId).
/// Returns whether an answer is on its way.
pub(crate) fn request(lua: &Lua, player: InstanceId) -> bool {
    let (allowed, user) = with_world(lua, |w| {
        let appearance = worn::id_property(&w.dom, player, "CharacterAppearanceId");
        let allowed = w.dom.bool_property(player, "CanLoadCharacterAppearance") != Some(false);
        (
            allowed,
            if appearance > 0 {
                appearance
            } else {
                worn::id_property(&w.dom, player, "UserId")
            },
        )
    });
    if !allowed {
        return false;
    }
    let Some(url) = web::url(lua, "avatar", &format!("/v1/users/{user}/avatar")) else {
        return false;
    };
    with_world(lua, |w| w.avatars_pending.insert(player));
    web::send(
        lua,
        WebRequest::get(url),
        Box::new(move |lua, answer| {
            let avatar = web::json(answer).map(|j| from_json(&j));
            with_world(lua, |w| {
                w.avatars_pending.remove(&player);
                if w.dom.is_destroyed(player) || w.dom.parent(player).is_none() {
                    return;
                }
                match avatar {
                    Ok(avatar) => {
                        w.area[AT].avatars.insert(player, avatar);
                    }
                    Err(e) => tracing::warn!("avatar of user {user}: {e}"),
                }
            });
            Ok(MultiValue::new())
        }),
    );
    true
}

/// Classes `Player:ClearCharacterAppearance` takes off the character
/// (creator-docs Player:ClearCharacterAppearance; its example also has
/// the ShirtGraphic a T-shirt wears).
const CLEARED_APPEARANCE: [&str; 6] = [
    "Accessory",
    "Shirt",
    "Pants",
    "CharacterMesh",
    "BodyColors",
    "ShirtGraphic",
];

/// `Player:ClearCharacterAppearance()`: removes worn appearance from the
/// player's character, leaving body part colors and the face; a player
/// without a character does nothing (creator-docs). A legacy T-Shirt Decal
/// named Shirt Graphic on the torso is taken off too (Inference: the page
/// mentions a torso Decal; the example removes a ShirtGraphic instance).
pub(super) fn clear_character_appearance(
    lua: &Lua,
    this: InstanceId,
    _: &Args,
) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        let Some(character) = w.dom.ref_property(this, "Character") else {
            return Ok(());
        };
        if w.dom.is_destroyed(character) {
            return Ok(());
        }
        let mut destroyed = Vec::new();
        for child in w.dom.children(character).to_vec() {
            let class = w.dom.class_name(child).to_owned();
            if CLEARED_APPEARANCE.contains(&class.as_str()) {
                if !w.is_client
                    && let Some(weld) = head_weld(&w.dom, child)
                {
                    w.dom.destroy(weld)?;
                }
                w.dom.destroy(child)?;
                destroyed.push(child);
                continue;
            }
            let torso = w.dom.is_a(child, "BasePart")
                && matches!(w.dom.name(child), "Torso" | "UpperTorso" | "LowerTorso");
            if torso {
                for decal in w.dom.children(child).to_vec() {
                    let legacy = w.dom.is_a(decal, "Decal")
                        && (w.dom.name(decal).eq_ignore_ascii_case("Shirt Graphic")
                            || w.dom.name(decal).eq_ignore_ascii_case("ShirtGraphic"));
                    if legacy {
                        w.dom.destroy(decal)?;
                        destroyed.push(decal);
                    }
                }
            }
        }
        if let Some(worn) = w.area[AT].looks.put_on.get_mut(&character) {
            worn.retain(|&(_, _, instance)| !destroyed.contains(&instance));
        }
        w.area[AT]
            .looks
            .applied_children
            .retain(|_, instance| !destroyed.contains(instance));
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

/// `Player:ClearCachedAvatarAppearance()`: forgets the look fetched for
/// this player so the next character load asks the avatar API again
/// (creator-docs); the character on screen is left as it is.
pub(super) fn clear_cached_avatar_appearance(
    lua: &Lua,
    this: InstanceId,
    _: &Args,
) -> ApiResult<Outcome> {
    with_world(lua, |w| {
        if !w.dom.is_destroyed(this) && w.dom.parent(this).is_some() {
            w.area[AT].avatars.remove(&this);
        }
    });
    Outcome::ret(lua, ())
}

/// `Player:LoadCharacter`/`LoadCharacterAsync` for a player with no cached
/// look asks the avatar API for the look before spawning: with a request
/// sent it returns that call's outcome, and the spawn resumes the calling
/// thread after the answer; `None` means spawn at once (a cached look,
/// appearance loading off, or no avatar endpoint).
pub(super) fn fetch_for_load(
    lua: &Lua,
    player: InstanceId,
    rules: Option<super::player_rules::SpawnRules>,
) -> ApiResult<Option<Outcome>> {
    let cached = with_world(lua, |w| w.area[AT].avatars.contains_key(&player));
    if cached {
        return Ok(None);
    }
    let (allowed, user) = with_world(lua, |w| {
        let appearance = worn::id_property(&w.dom, player, "CharacterAppearanceId");
        let allowed = !w.dom.is_destroyed(player)
            && w.dom.parent(player).is_some()
            && w.dom.bool_property(player, "CanLoadCharacterAppearance") != Some(false);
        (
            allowed,
            if appearance > 0 {
                appearance
            } else {
                worn::id_property(&w.dom, player, "UserId")
            },
        )
    });
    if !allowed {
        return Ok(None);
    }
    let Some(url) = web::url(lua, "avatar", &format!("/v1/users/{user}/avatar")) else {
        return Ok(None);
    };
    with_world(lua, |w| w.avatars_pending.insert(player));
    let outcome = web::call(
        lua,
        WebRequest::get(url),
        Box::new(move |lua, answer| {
            let avatar = web::json(answer).map(|j| from_json(&j));
            let alive = with_world(lua, |w| {
                w.avatars_pending.remove(&player);
                if w.dom.is_destroyed(player) || w.dom.parent(player).is_none() {
                    return false;
                }
                match avatar {
                    Ok(avatar) => {
                        w.area[AT].avatars.insert(player, avatar);
                    }
                    Err(e) => tracing::warn!("avatar of user {user}: {e}"),
                }
                true
            });
            if alive {
                match rules {
                    Some(rules) => {
                        super::player_rules::spawn_with_rules(lua, player, rules)
                            .map_err(|e| e.0)?;
                    }
                    None => {
                        super::spawn_character(lua, player).map_err(|e| e.0)?;
                    }
                }
            }
            Ok(MultiValue::new())
        }),
    )?;
    Ok(Some(outcome))
}

/// Paint a new body, scale it and give its Humanoid a HumanoidDescription
/// of `avatar`, as Roblox's own spawning does (observed: Studio's
/// characters carry Body Colors and the description they were built from).
pub(super) fn dress(dom: &mut Dom, model: InstanceId, avatar: &Avatar) -> Result<(), DomError> {
    paint(dom, model, &avatar.colors)?;
    let colors = dom.create_by_name("BodyColors")?;
    dom.set_name(colors, "Body Colors".into())?;
    for (i, c) in avatar.colors.iter().enumerate() {
        dom.set_property_by_name(
            colors,
            &format!("{}3", DESCRIPTION_COLORS[i]),
            Value::Color3(*c),
        )?;
    }
    dom.set_parent(colors, Some(model))?;
    let Some(humanoid) = dom.find_first_child_of_class(model, "Humanoid") else {
        return Ok(());
    };
    scale(dom, model, Scales::UNSCALED, avatar.scales)?;
    if dom.enum_item_property(humanoid, "RigType") == Some("R15") {
        hold_scales(dom, humanoid, avatar.scales, true)?;
    }
    let description = dom.create_by_name("HumanoidDescription")?;
    write_description(dom, description, avatar)?;
    dom.set_parent(description, Some(humanoid))
}

pub(super) fn apply_spawn_description(
    w: &mut World,
    model: InstanceId,
    description: InstanceId,
    avatar: &Avatar,
) -> Result<(), DomError> {
    let Some(humanoid) = w.dom.find_first_child_of_class(model, "Humanoid") else {
        return Ok(());
    };
    let current = w
        .dom
        .find_first_child_of_class(humanoid, "HumanoidDescription");
    let from = current.map_or(Scales::UNSCALED, |d| read_description(&w.dom, d).scales);
    paint(&mut w.dom, model, &avatar.colors)?;
    if let Some(colors) = w.dom.find_first_child_of_class(model, "BodyColors") {
        for (i, c) in avatar.colors.iter().enumerate() {
            w.dom.set_property_by_name(
                colors,
                &format!("{}3", DESCRIPTION_COLORS[i]),
                Value::Color3(*c),
            )?;
        }
    } else {
        let colors = w.dom.create_by_name("BodyColors")?;
        w.dom.set_name(colors, "Body Colors".into())?;
        for (i, c) in avatar.colors.iter().enumerate() {
            w.dom.set_property_by_name(
                colors,
                &format!("{}3", DESCRIPTION_COLORS[i]),
                Value::Color3(*c),
            )?;
        }
        w.dom.set_parent(colors, Some(model))?;
    }
    scale(&mut w.dom, model, from, avatar.scales)?;
    hold_scales(&mut w.dom, humanoid, avatar.scales, false)?;
    description_parts::replace_applied(
        &mut w.dom,
        &mut w.area[AT].looks.applied_children,
        humanoid,
        model,
        description,
        true,
    )
}

pub(super) fn warn_duplicate_description_assets(w: &mut World, description: InstanceId) {
    let (name, duplicate_costume, duplicate_body) = {
        let dom = &w.dom;
        let mut costume = Vec::new();
        let mut body = Vec::new();
        let mut duplicate_costume = false;
        let mut duplicate_body = false;
        for (property, ..) in worn::ACCESSORY_SLOTS {
            let raw = dom
                .string_property(description, property)
                .unwrap_or_default();
            for id in raw
                .split(',')
                .filter_map(|part| part.trim().parse::<i64>().ok())
                .filter(|&id| id > 0)
            {
                if costume.contains(&id) {
                    duplicate_costume = true;
                } else {
                    costume.push(id);
                }
            }
        }
        for (i, (property, _)) in worn::SINGLE_SLOTS.iter().enumerate() {
            let id = worn::id_property(dom, description, property);
            if id <= 0 {
                continue;
            }
            if i >= 4 {
                if body.contains(&id) {
                    duplicate_body = true;
                } else {
                    body.push(id);
                }
            } else if costume.contains(&id) {
                duplicate_costume = true;
            } else {
                costume.push(id);
            }
        }
        (
            dom.name(description).to_owned(),
            duplicate_costume,
            duplicate_body,
        )
    };
    if duplicate_costume && duplicate_body {
        w.push_log(
            crate::MessageType::Warning,
            format!("{name} has duplicate costume assets and body parts"),
        );
    } else if duplicate_costume {
        w.push_log(
            crate::MessageType::Warning,
            format!("{name} has duplicate costume assets"),
        );
    } else if duplicate_body {
        w.push_log(
            crate::MessageType::Warning,
            format!("{name} has duplicate body parts"),
        );
    }
}

fn paint(dom: &mut Dom, model: InstanceId, colors: &[Color3; 6]) -> Result<(), DomError> {
    for (names, color) in PAINTED.iter().zip(colors) {
        for name in *names {
            if let Some(part) = dom
                .find_first_child(model, name, false)
                .filter(|&part| dom.is_a(part, "BasePart"))
            {
                dom.set_property_by_name(part, "Color", Value::Color3(*color))?;
            }
        }
    }
    Ok(())
}

pub(crate) fn paint_body_colors(dom: &mut Dom, colors: InstanceId) -> Result<(), DomError> {
    let Some(model) = dom
        .parent(colors)
        .filter(|&m| dom.find_first_child_of_class(m, "Humanoid").is_some())
    else {
        return Ok(());
    };
    for (i, name) in DESCRIPTION_COLORS.iter().enumerate() {
        let Some(color) = dom.color3_property(colors, &format!("{name}3")) else {
            continue;
        };
        for part in PAINTED[i] {
            if let Some(part) = dom
                .find_first_child(model, part, false)
                .filter(|&part| dom.is_a(part, "BasePart"))
            {
                dom.set_property_by_name(part, "Color", Value::Color3(color))?;
            }
        }
    }
    Ok(())
}

fn write_description(dom: &mut Dom, d: InstanceId, avatar: &Avatar) -> Result<(), DomError> {
    avatar.worn.write(dom, d)?;
    for (name, c) in DESCRIPTION_COLORS.iter().zip(&avatar.colors) {
        dom.set_property_by_name(d, name, Value::Color3(*c))?;
    }
    let s = avatar.scales;
    for (name, v) in [
        ("HeightScale", s.height),
        ("WidthScale", s.width),
        ("DepthScale", s.depth),
        ("HeadScale", s.head),
        ("BodyTypeScale", s.body_type),
        ("ProportionScale", s.proportion),
    ] {
        dom.set_property_by_name(d, name, Value::Float32(v))?;
    }
    Ok(())
}

pub(super) fn read_description(dom: &Dom, d: InstanceId) -> Avatar {
    let mut avatar = Avatar::default();
    for (i, name) in DESCRIPTION_COLORS.iter().enumerate() {
        if let Some(c) = dom.color3_property(d, name) {
            avatar.colors[i] = c;
        }
    }
    let s = avatar.scales;
    let scale = |name, default| dom.float_property(d, name).unwrap_or(default);
    avatar.scales = Scales {
        height: scale("HeightScale", s.height),
        width: scale("WidthScale", s.width),
        depth: scale("DepthScale", s.depth),
        head: scale("HeadScale", s.head),
        body_type: scale("BodyTypeScale", s.body_type),
        proportion: scale("ProportionScale", s.proportion),
    };
    avatar.worn = Worn::read(dom, d);
    avatar
}

/// A part's size factor at `scales`: its Rthro blend times the classic
/// scales (the head's own, the rest's width, height and depth), which
/// multiply in Studio 0.744.
fn part_factor(name: &str, scales: Scales) -> glam::Vec3 {
    let side = name
        .strip_prefix("Left")
        .or_else(|| name.strip_prefix("Right"))
        .unwrap_or(name);
    let rthro =
        RTHRO
            .iter()
            .find(|(n, ..)| *n == side)
            .map_or(glam::Vec3::ONE, |&(_, wide, slender)| {
                let slim = scales.proportion.clamp(0.0, 1.0);
                let shape = glam::Vec3::from(wide).lerp(slender.into(), slim);
                glam::Vec3::ONE.lerp(shape, scales.body_type.clamp(0.0, 1.0))
            });
    let classic = if name == "Head" {
        glam::Vec3::splat(scales.head)
    } else {
        glam::Vec3::new(scales.width, scales.height, scales.depth)
    };
    rthro * classic
}

fn scaled_as(dom: &Dom, part: InstanceId) -> Option<String> {
    let worn = dom
        .parent(part)
        .is_some_and(|parent| dom.is_a(parent, "Accoutrement"));
    if !worn {
        return Some(dom.name(part).to_owned());
    }
    let held_by = dom.ref_property(accessories::weld(dom, part)?, "Part1")?;
    Some(dom.name(held_by).to_owned())
}

fn rescale_part(
    dom: &mut Dom,
    part: InstanceId,
    name: &str,
    from: Scales,
    to: Scales,
) -> Result<glam::Vec3, DomError> {
    let Some(size) = dom.vector3_property(part, "Size") else {
        return Ok(glam::Vec3::ONE);
    };
    let original = match dom.find_first_child(part, "OriginalSize", false) {
        Some(id) => dom.vector3_property(id, "Value").unwrap_or(size),
        None => {
            let original = size / part_factor(name, from);
            let id = dom.create_by_name("Vector3Value")?;
            dom.set_name(id, "OriginalSize".into())?;
            dom.set_property_by_name(id, "Value", Value::Vector3(Vector3(original)))?;
            dom.set_parent(id, Some(part))?;
            original
        }
    };
    let target = original * part_factor(name, to);
    if size == target
        || !target.is_finite()
        || target.min_element() <= 0.0
        || size.min_element() <= 0.0
    {
        return Ok(glam::Vec3::ONE);
    }
    resize(dom, part, target / size)?;
    Ok(target / size)
}

pub(super) fn fit_accessory(
    dom: &mut Dom,
    humanoid: InstanceId,
    handle: InstanceId,
    held_by: InstanceId,
) -> Result<(), DomError> {
    if dom.bool_property(humanoid, "AutomaticScalingEnabled") == Some(false) {
        return Ok(());
    }
    let scales = if dom.enum_item_property(humanoid, "RigType") == Some("R15") {
        requested_scales(dom, humanoid).0
    } else {
        Scales::UNSCALED
    };
    let name = dom.name(held_by).to_owned();
    rescale_part(dom, handle, &name, Scales::UNSCALED, scales).map(drop)
}

const SCALE_VALUES: [&str; 6] = [
    "BodyHeightScale",
    "BodyWidthScale",
    "BodyDepthScale",
    "BodyTypeScale",
    "BodyProportionScale",
    "HeadScale",
];

const LEAST_SCALE: f64 = 0.01;

pub(crate) struct Rescale {
    humanoid: InstanceId,
    from: Scales,
}

fn simulates(w: &World, humanoid: InstanceId) -> bool {
    !w.is_client || w.area[AT].looks.client_humanoids.contains(&humanoid)
}

pub(crate) fn before_scale_write(
    lua: &Lua,
    id: InstanceId,
    name: &str,
    value: &mut Value,
) -> Option<Rescale> {
    with_world(lua, |w| {
        let dom = &w.dom;
        let scale_value =
            |id: InstanceId| dom.is_a(id, "NumberValue") && SCALE_VALUES.contains(&dom.name(id));
        let humanoid = match (name, &*value) {
            ("Value", _) if scale_value(id) => dom.parent(id)?,
            ("Parent", Value::Ref(Some(parent))) if scale_value(id) => {
                InstanceId::from_ref(*parent)
            }
            ("AutomaticScalingEnabled", Value::Bool(true)) => id,
            _ => return None,
        };
        if !dom.is_a(humanoid, "Humanoid") || !simulates(w, humanoid) {
            return None;
        }
        let clamped = !matches!(dom.name(id), "BodyTypeScale" | "BodyProportionScale");
        if let ("Value", Value::Float64(n), true) = (name, &mut *value, clamped) {
            *n = n.max(LEAST_SCALE);
        }
        let from = if name != "Value" {
            Scales::UNSCALED
        } else {
            requested_scales(dom, humanoid).0
        };
        Some(Rescale { humanoid, from })
    })
}

pub(crate) fn after_scale_write(lua: &Lua, rescale: &Rescale) -> ApiResult<()> {
    mutate(lua, |w| {
        let Some(model) = w.dom.parent(rescale.humanoid) else {
            return Ok(());
        };
        let to = requested_scales(&w.dom, rescale.humanoid).0;
        scale(&mut w.dom, model, rescale.from, to)
    })
}

/// Resize an R15 body from scales `from` to `to`, when its Humanoid
/// scales automatically: each part, its attachments and its ends of
/// joints by [`part_factor`], then its HipHeight to the legs' new
/// length. Matches Studio for bodies of Classic parts (the rig file's).
fn scale(dom: &mut Dom, model: InstanceId, from: Scales, to: Scales) -> Result<(), DomError> {
    let Some(humanoid) = dom.find_first_child_of_class(model, "Humanoid") else {
        return Ok(());
    };
    if from == to
        || dom.enum_item_property(humanoid, "RigType") != Some("R15")
        || dom.bool_property(humanoid, "AutomaticScalingEnabled") == Some(false)
    {
        return Ok(());
    }
    let parts: Vec<InstanceId> = dom
        .descendants(model)
        .into_iter()
        .filter(|&p| dom.is_a(p, "BasePart"))
        .collect();
    let mut factors = FxHashMap::default();
    for part in parts {
        if let Some(name) = scaled_as(dom, part) {
            factors.insert(part, rescale_part(dom, part, &name, from, to)?);
        }
    }
    let factor = |part: InstanceId| factors.get(&part).copied().unwrap_or(glam::Vec3::ONE);
    for joint in dom.descendants(model) {
        if !dom.is_a(joint, "JointInstance") {
            continue;
        }
        for (end, frame) in [("Part0", "C0"), ("Part1", "C1")] {
            if let (Some(part), Some(mut cf)) = (
                dom.ref_property(joint, end),
                dom.cframe_property(joint, frame),
            ) {
                cf.position *= factor(part);
                dom.set_property_by_name(joint, frame, Value::CFrame(cf))?;
            }
        }
    }
    snap(dom, model)?;
    if let Some(hip) = hip_height(dom, model) {
        dom.set_property_by_name(humanoid, "HipHeight", Value::Float32(hip))?;
    }
    Ok(())
}

/// How far the legs reach below the root part's bottom, which an
/// automatically scaled R15 Humanoid's HipHeight follows (Studio 0.744:
/// 2 for the rig file as it is, 2.1924 for a new description's body).
fn hip_height(dom: &Dom, model: InstanceId) -> Option<f32> {
    let root = super::root_part(dom, model)?;
    let to_root = dom.cframe_property(root, "CFrame")?.inverse();
    let root_half = dom.vector3_property(root, "Size")?.y / 2.0;
    let lowest = dom
        .children(model)
        .iter()
        .filter(|&&p| {
            let name = dom.name(p);
            dom.is_a(p, "BasePart") && (name.contains("Leg") || name.contains("Foot"))
        })
        .filter_map(|&p| {
            let at = to_root * dom.cframe_property(p, "CFrame")?;
            let size = dom.vector3_property(p, "Size")?;
            Some(at.position.y - at.box_reach(size).y)
        })
        .reduce(f32::min)?;
    Some(-lowest - root_half)
}

fn hold_scales(
    dom: &mut Dom,
    humanoid: InstanceId,
    s: Scales,
    create: bool,
) -> Result<(), DomError> {
    for (name, value) in [
        ("BodyHeightScale", s.height),
        ("BodyWidthScale", s.width),
        ("BodyDepthScale", s.depth),
        ("BodyTypeScale", s.body_type),
        ("BodyProportionScale", s.proportion),
        ("HeadScale", s.head),
    ] {
        let held = match dom.find_first_child(humanoid, name, false) {
            Some(held) if dom.is_a(held, "NumberValue") => held,
            None if create => {
                let held = dom.create_by_name("NumberValue")?;
                dom.set_name(held, name.into())?;
                dom.set_parent(held, Some(humanoid))?;
                held
            }
            _ => continue,
        };
        dom.set_property_by_name(held, "Value", Value::Float64(f64::from(value)))?;
    }
    Ok(())
}

fn requested_scales(dom: &Dom, h: InstanceId) -> (Scales, bool) {
    let mut scales = dom
        .find_first_child_of_class(h, "HumanoidDescription")
        .map_or(Scales::UNSCALED, |d| read_description(dom, d).scales);
    let mut explicit = false;
    for (key, to) in [
        ("BodyHeightScale", &mut scales.height),
        ("BodyWidthScale", &mut scales.width),
        ("BodyDepthScale", &mut scales.depth),
        ("BodyTypeScale", &mut scales.body_type),
        ("BodyProportionScale", &mut scales.proportion),
        ("HeadScale", &mut scales.head),
    ] {
        if let Some(n) = dom
            .find_first_child(h, key, false)
            .filter(|&id| dom.is_a(id, "NumberValue"))
            .and_then(|id| dom.number_property(id, "Value"))
            .filter(|v| v.is_finite())
        {
            *to = n as f32;
            explicit = true;
        }
    }
    (scales, explicit)
}

fn resize(dom: &mut Dom, part: InstanceId, factor: glam::Vec3) -> Result<(), DomError> {
    if factor == glam::Vec3::ONE {
        return Ok(());
    }
    if let Some(size) = dom.vector3_property(part, "Size") {
        dom.set_property_by_name(part, "Size", Value::Vector3(Vector3(size * factor)))?;
    }
    for child in dom.children(part).to_vec() {
        if dom.is_a(child, "Attachment")
            && let Some(mut cf) = dom.cframe_property(child, "CFrame")
        {
            cf.position *= factor;
            dom.set_property_by_name(child, "CFrame", Value::CFrame(cf))?;
        }
    }
    Ok(())
}

/// Rebuilding must never compound an earlier resize. The body scale
/// NumberValues describe the requested size, OriginalSize the unscaled one.
pub(super) fn prepare_rig(dom: &mut Dom, model: InstanceId, h: InstanceId) -> Result<(), DomError> {
    if let Some(colors) = dom.find_first_child_of_class(model, "BodyColors") {
        let palette = DESCRIPTION_COLORS.map(|name| {
            dom.color3_property(colors, &format!("{name}3"))
                .unwrap_or_default()
        });
        paint(dom, model, &palette)?;
    }
    if dom.enum_item_property(h, "RigType") != Some("R15")
        || dom.bool_property(h, "AutomaticScalingEnabled") == Some(false)
    {
        return Ok(());
    }
    let (scales, explicit) = requested_scales(dom, h);
    for part in dom.children(model).to_vec() {
        if dom.is_a(part, "BasePart") {
            fit_part(dom, part, scales, explicit, false)?;
        }
    }
    Ok(())
}

fn fit_part(
    dom: &mut Dom,
    part: InstanceId,
    scales: Scales,
    explicit: bool,
    new_part: bool,
) -> Result<(), DomError> {
    let Some(size) = dom.vector3_property(part, "Size") else {
        return Ok(());
    };
    let original = match dom.find_first_child(part, "OriginalSize", false) {
        Some(id) => dom.vector3_property(id, "Value").unwrap_or(size),
        None if explicit => {
            let id = dom.create_by_name("Vector3Value")?;
            dom.set_name(id, "OriginalSize".into())?;
            dom.set_property_by_name(id, "Value", Value::Vector3(Vector3(size)))?;
            dom.set_parent(id, Some(part))?;
            size
        }
        None if new_part => size,
        None => return Ok(()),
    };
    let target = original * part_factor(dom.name(part), scales);
    if size == target
        || !target.is_finite()
        || target.min_element() <= 0.0
        || size.min_element() <= 0.0
    {
        return Ok(());
    }
    resize(dom, part, target / size)
}

/// A replacement arrives at its original size, even if there was
/// no OriginalSize child on the asset.
pub(super) fn fit_replacement(
    dom: &mut Dom,
    character: InstanceId,
    part: InstanceId,
) -> Result<(), DomError> {
    let Some(h) = dom.find_first_child_of_class(character, "Humanoid") else {
        return Ok(());
    };
    if dom.enum_item_property(h, "RigType") != Some("R15")
        || dom.bool_property(h, "AutomaticScalingEnabled") == Some(false)
    {
        return Ok(());
    }
    let (scales, explicit) = requested_scales(dom, h);
    fit_part(dom, part, scales, explicit, true)
}

/// After a body's parts changed: each goes where its joints hold it and
/// an automatically scaled R15 Humanoid's HipHeight fits its legs.
pub(super) fn refit(dom: &mut Dom, character: InstanceId) -> Result<(), DomError> {
    snap(dom, character)?;
    let Some(humanoid) = dom.find_first_child_of_class(character, "Humanoid") else {
        return Ok(());
    };
    let fits = dom.enum_item_property(humanoid, "RigType") == Some("R15")
        && dom.bool_property(humanoid, "AutomaticScalingEnabled") != Some(false);
    if fits && let Some(hip) = hip_height(dom, character) {
        dom.set_property_by_name(humanoid, "HipHeight", Value::Float32(hip))?;
    }
    Ok(())
}

/// Put each part where its joints hold it, from the root part out.
fn snap(dom: &mut Dom, model: InstanceId) -> Result<(), DomError> {
    let Some(root) = super::root_part(dom, model) else {
        return Ok(());
    };
    let joints: Vec<(InstanceId, InstanceId, CFrame, CFrame)> = dom
        .descendants(model)
        .into_iter()
        .filter(|&j| dom.is_a(j, "JointInstance") || dom.is_a(j, "AnimationConstraint"))
        .filter_map(|j| {
            let [p0, p1] = endpoints(dom, j);
            let [c0, c1] = frames(dom, j);
            Some((p0?, p1?, c0, c1))
        })
        .collect();
    let mut placed = vec![root];
    let mut i = 0;
    while i < placed.len() {
        let from = placed[i];
        i += 1;
        let Some(at) = dom.cframe_property(from, "CFrame") else {
            continue;
        };
        for &(p0, p1, c0, c1) in &joints {
            let (other, cf) = if p0 == from {
                (p1, at * c0 * c1.inverse())
            } else if p1 == from {
                (p0, at * c1 * c0.inverse())
            } else {
                continue;
            };
            if !placed.contains(&other) {
                dom.set_property_by_name(other, "CFrame", Value::CFrame(cf))?;
                placed.push(other);
            }
        }
    }
    Ok(())
}

/// Put on what `player`'s look wears, on the character just spawned for
/// it: not on a StarterCharacter, which is used as it is (Confirmed:
/// creator-docs Player.CharacterAppearanceLoaded doesn't fire for one).
/// `CharacterAppearanceLoaded` fires once everything has come.
pub(super) fn wear(
    lua: &Lua,
    player: InstanceId,
    character: InstanceId,
    rules: Option<&SpawnRules>,
) {
    let assets = with_world(lua, |w| {
        let starter = w
            .dom
            .find_service("StarterPlayer")
            .and_then(|sp| w.dom.find_first_child(sp, "StarterCharacter", false))
            .is_some_and(|c| w.dom.is_a(c, "Model"));
        (!starter).then(|| {
            let mut assets = w.area[AT]
                .avatars
                .get(&player)
                .map(|a| a.worn.assets())
                .unwrap_or_default();
            if let Some(rules) = rules {
                let r15 = w
                    .dom
                    .find_first_child_of_class(character, "Humanoid")
                    .is_some_and(|h| w.dom.enum_item_property(h, "RigType") == Some("R15"));
                rules.dress(&mut assets, r15);
            }
            assets
        })
    });
    if let Some(assets) = assets {
        let rules = rules.map(|r| r.accessories);
        let heard = with_world(lua, |w| {
            w.dom.bool_property(player, "CanLoadCharacterAppearance") != Some(false)
        });
        let player = heard.then_some(player);
        dressing::start_with(lua, character, player, assets, None, None, rules);
    }
}

pub(super) fn wear_description(
    lua: &Lua,
    player: InstanceId,
    character: InstanceId,
    avatar: &Avatar,
    thread: Option<Thread>,
) -> bool {
    dressing::start(
        lua,
        character,
        Some(player),
        avatar.worn.assets(),
        thread,
        None,
    )
}

pub(super) fn load_character_appearance(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    if a.get(0).is_nil() {
        return Outcome::ret(lua, ());
    }
    let item = a.instance(0)?;
    if with_world(lua, |w| w.dom.is_a(item, "Tool")) {
        if with_world(lua, |w| w.reloaded.contains(&this)) {
            return Outcome::ret(lua, ());
        }
        let gear = mutate(lua, |w| {
            if let Some(gear) = w.dom.find_first_child(this, "StarterGear", false) {
                return Ok(gear);
            }
            let gear = w.dom.create_by_name("StarterGear")?;
            w.dom.set_parent(gear, Some(this))?;
            Ok(gear)
        })?;
        crate::runtime::removal::set_parent(lua, item, Some(gear)).map_err(ScriptError::from)?;
        return Outcome::ret(lua, ());
    }
    let parent = with_world(lua, |w| {
        let dom = &w.dom;
        let worn = ["CharacterAppearance", "Accoutrement", "BasePart"];
        worn.iter()
            .any(|class| dom.is_a(item, class))
            .then(|| dom.ref_property(this, "Character"))
            .flatten()
    });
    let Some(parent) = parent else {
        return Outcome::ret(lua, ());
    };
    crate::runtime::removal::set_parent(lua, item, Some(parent)).map_err(ScriptError::from)?;
    mutate(lua, |w| {
        if w.dom.is_a(item, "Accoutrement") {
            accessories::attach(&mut w.dom, parent, item)?;
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

/// `Player:HasAppearanceLoaded()`: whether its character's look is all on
/// (creator-docs).
pub(super) fn has_appearance_loaded(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let loaded = with_world(lua, |w| {
        w.dom
            .ref_property(this, "Character")
            .is_some_and(|c| w.area[AT].looks.loaded.contains(&c))
    });
    Outcome::ret(lua, loaded)
}

/// `Humanoid:ApplyDescription(description)` and its Async name: the body
/// takes the description's colors and scales at once, then what it wears
/// changes where it differs from what the last description put on, and
/// the call returns once that's on (Confirmed: creator-docs, it yields,
/// and assumes nothing else changed the character between calls). The
/// Humanoid keeps a copy as its applied description.
pub(super) fn apply_description(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    apply(lua, this, a, false)
}

/// `Humanoid:ApplyDescriptionReset(description)` and its Async name: as
/// ApplyDescription, but everything worn comes off first, whatever put it
/// on (Confirmed: creator-docs, it always makes the look match).
pub(super) fn apply_description_reset(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    apply(lua, this, a, true)
}

/// The classes a reset takes off a character.
const TAKEN_OFF: [&str; 4] = ["Accessory", "Shirt", "Pants", "ShirtGraphic"];

fn apply(lua: &Lua, this: InstanceId, a: &Args, reset: bool) -> ApiResult<Outcome> {
    let description = a.instance(0)?;
    if with_world(lua, |w| {
        w.is_client && !w.area[AT].looks.client_humanoids.contains(&this)
    }) {
        return Err(ScriptError(
            "Humanoid::ApplyDescription() can only be called by the backend server".into(),
        ));
    }
    let rootless = with_world(lua, |w| {
        let dom = &w.dom;
        dom.enum_item_property(this, "RigType") == Some("R15")
            && dom.parent(this).is_some_and(|model| {
                dom.find_first_child(model, "HumanoidRootPart", false)
                    .is_none()
            })
    });
    if rootless {
        return Err(ScriptError(
            "Humanoid::ApplyDescription() Humanoid has no HumanoidRootPart".into(),
        ));
    }
    let load = mutate(lua, |w| {
        let dom = &mut w.dom;
        let Some(model) = dom.parent(this) else {
            return Ok(None);
        };
        let to = read_description(dom, description);
        let current = dom.find_first_child_of_class(this, "HumanoidDescription");
        let from = current.map_or_else(Scales::default, |d| read_description(dom, d).scales);
        paint(dom, model, &to.colors)?;
        if let Some(colors) = dom.find_first_child_of_class(model, "BodyColors") {
            for (i, c) in to.colors.iter().enumerate() {
                dom.set_property_by_name(
                    colors,
                    &format!("{}3", DESCRIPTION_COLORS[i]),
                    Value::Color3(*c),
                )?;
            }
        }
        scale(dom, model, from, to.scales)?;
        hold_scales(dom, this, to.scales, false)?;
        let wanted = to.worn.assets();
        let mut worn = w.area[AT].looks.put_on.remove(&model).unwrap_or_default();
        if reset {
            for c in dom.children(model).to_vec() {
                if TAKEN_OFF.iter().any(|class| dom.is_a(c, class)) {
                    dom.destroy(c)?;
                }
            }
            worn.retain(|&(slot, ..)| slot.is_body());
        }
        description_parts::replace_applied(
            dom,
            &mut w.area[AT].looks.applied_children,
            this,
            model,
            description,
            !reset,
        )?;
        // Off comes what the description no longer lists; body parts stay
        // until another replaces them (Approximation: Roblox puts the
        // default part back).
        let mut kept = Vec::new();
        for (slot, id, instance) in worn {
            if slot.is_body() || wanted.contains(&(slot, id)) {
                kept.push((slot, id, instance));
            } else if !w.dom.is_destroyed(instance) {
                w.dom.destroy(instance)?;
            }
        }
        let load: Vec<(Slot, i64)> = wanted
            .into_iter()
            .filter(|&(slot, id)| !kept.iter().any(|&(s, i, _)| (s, i) == (slot, id)))
            .collect();
        w.area[AT].looks.put_on.insert(model, kept);
        Ok(Some((model, load)))
    })?;
    let Some((model, load)) = load else {
        return Outcome::ret(lua, ());
    };
    if dressing::start(
        lua,
        model,
        None,
        load,
        Some(lua.current_thread()),
        Some(this),
    ) {
        return Outcome::ret(lua, ());
    }
    Ok(Outcome::Yield)
}

/// `Humanoid:GetAppliedDescription()`: a copy of the description the body
/// was last dressed in.
pub(super) fn get_applied_description(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let copy = mutate(lua, |w| {
        let dom = &mut w.dom;
        let copy = match dom.find_first_child_of_class(this, "HumanoidDescription") {
            Some(d) => dom.clone_instance(d),
            None => None,
        };
        match copy {
            Some(copy) => Ok(copy),
            None => dom.create_by_name("HumanoidDescription"),
        }
    })?;
    ret_instance(lua, Some(copy))
}

/// A new HumanoidDescription holding `avatar`'s look, detached.
pub(super) fn description_from_avatar(lua: &Lua, avatar: &Avatar) -> Result<InstanceId, String> {
    with_world(lua, |w| {
        let d = w.dom.create_by_name("HumanoidDescription")?;
        write_description(&mut w.dom, d, avatar)?;
        Ok::<_, DomError>(d)
    })
    .map_err(|e| e.to_string())
}

/// `Players:GetHumanoidDescriptionFromUserId(id)`: `GET
/// avatar/v1/users/{id}/avatar` read into a new HumanoidDescription; with
/// no endpoint, the default look's.
pub(super) fn description_from_user_id(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user = a.number(0)? as i64;
    let make = |lua: &Lua, avatar: &Avatar| -> Result<MultiValue, String> {
        let d = description_from_avatar(lua, avatar)?;
        let ud = push_instance(lua, d).map_err(|e| e.to_string())?;
        Ok(MultiValue::from_vec(vec![mlua::Value::UserData(ud)]))
    };
    let Some(url) = web::url(lua, "avatar", &format!("/v1/users/{user}/avatar")) else {
        let values = make(lua, &Avatar::default()).map_err(crate::runtime::ctx::ScriptError)?;
        return Ok(Outcome::Return(values));
    };
    web::call(
        lua,
        WebRequest::get(url),
        Box::new(move |lua, answer| make(lua, &from_json(&web::json(answer)?))),
    )
}

/// `Players:GetCharacterAppearanceInfoAsync(userId)`: the avatar API's
/// answer for the user as a table, read as `JSONDecode` reads it
/// (Confirmed: creator-docs lists the same fields, `assets`,
/// `bodyColors`, `scales`, `playerAvatarType` and the rest, as the API
/// gives them). With no `avatar` endpoint it fails as Roblox does
/// offline (Inference).
pub(super) fn character_appearance_info(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user = a.number(0)? as i64;
    let Some(url) = web::url(lua, "avatar", &format!("/v1/users/{user}/avatar")) else {
        return Err(ScriptError("HttpError: ConnectFail".into()));
    };
    web::call(
        lua,
        WebRequest::get(url),
        Box::new(move |lua, answer| {
            let json = web::json(answer)?;
            let text = serde_json::to_vec(&json).map_err(|e| e.to_string())?;
            let value = crate::api::methods::web::json::read(lua, &text).map_err(|e| e.0)?;
            Ok(MultiValue::from_vec(vec![value]))
        }),
    )
}
