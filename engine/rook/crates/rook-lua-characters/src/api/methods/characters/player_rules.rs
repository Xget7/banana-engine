use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::{Dom, InstanceId};
use rook_types::Value;

use super::accessory_rules::AccessoryRules;
use super::avatar_rules::Collision;
use super::clothing_rules::ClothingRules;
use super::rigs::{RigChoice, RigType};
use super::rule_settings::{self, Category, key_label};
use super::worn::Slot;
use super::{appearance, with_world};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError};
use crate::types::enums::item_name;

const LOAD: &str = "Player::LoadCharacterWithAvatarRulesAsync()";
const NOT_RULES: &str =
    "Argument 1 is invalid: expected an 'AvatarRules' instance or a table describing one";
const CATEGORIES: &str = "AvatarAbilityRules, AvatarAccessoryRules, AvatarAnimationRules, \
     AvatarBodyRules, AvatarClothingRules, AvatarCollisionRules";

#[derive(Clone, Copy)]
pub(super) struct SpawnRules {
    pub(super) rig: RigChoice,
    pub(super) collision: Collision,
    pub(super) accessories: AccessoryRules,
    pub(super) clothing: ClothingRules,
}

impl Default for SpawnRules {
    fn default() -> Self {
        Self {
            rig: RigChoice::Experience,
            collision: Collision::default(),
            accessories: AccessoryRules::default(),
            clothing: ClothingRules::default(),
        }
    }
}

impl SpawnRules {
    pub(super) fn overrides(&self, r15: bool) -> impl Iterator<Item = (Slot, i64)> {
        self.accessories
            .overrides(r15)
            .chain(self.clothing.overrides(r15))
    }

    pub(super) fn dress(&self, assets: &mut Vec<(Slot, i64)>, r15: bool) {
        for slot in self.clothing.stripped(r15) {
            assets.retain(|&(worn, _)| worn != slot);
        }
        for (slot, id) in self.overrides(r15) {
            assets.retain(|&(worn, _)| worn != slot);
            if id > 0 {
                assets.push((slot, id));
            }
        }
    }
}

pub(super) fn load_character_with_avatar_rules(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let parsed = parse_rules(lua, a, LOAD)?;
    if with_world(lua, |w| w.is_client) {
        return Err(ScriptError(
            "LoadCharacter can only be called by the backend server".into(),
        ));
    }
    let rules = with_world(lua, |w| rules_for(w, this, parsed));
    if let Some(outcome) = appearance::fetch_for_load(lua, this, Some(rules))? {
        return Ok(outcome);
    }
    spawn_with_rules(lua, this, rules)?;
    Outcome::ret(lua, ())
}

pub(super) fn spawn_with_rules(
    lua: &Lua,
    player: InstanceId,
    rules: SpawnRules,
) -> ApiResult<InstanceId> {
    let (character, _) = super::spawn_character_with(lua, player, None, Some(rules), None)?;
    Ok(character)
}

pub(super) fn loads_appearance(dom: &Dom, player: InstanceId) -> bool {
    dom.find_service("StarterPlayer")
        .is_none_or(|starter| dom.bool_property(starter, "LoadCharacterAppearance") != Some(false))
        && dom.bool_property(player, "CanLoadCharacterAppearance") != Some(false)
}

fn rules_for(
    w: &crate::runtime::world::World,
    player: InstanceId,
    asked: SpawnRules,
) -> SpawnRules {
    let dom = &w.dom;
    let starter = dom.find_service("StarterPlayer");
    let has_character = starter.is_some_and(|starter| {
        dom.find_first_child(starter, "StarterCharacter", false)
            .is_some_and(|c| dom.is_a(c, "Model"))
    });
    if has_character {
        return SpawnRules::default();
    }
    if loads_appearance(dom, player) {
        asked
    } else {
        SpawnRules {
            rig: asked.rig,
            ..SpawnRules::default()
        }
    }
}

pub(super) fn parse_rules(lua: &Lua, a: &Args, method: &str) -> ApiResult<SpawnRules> {
    match a.get(0) {
        LuaValue::Nil => Err(a.missing(0)),
        LuaValue::Table(table) => parse_table(lua, table, method),
        LuaValue::UserData(_) => {
            let id = a.instance(0)?;
            parse_instance(lua, id, method)
        }
        _ => Err(ScriptError(NOT_RULES.into())),
    }
}

fn body_rig(lua: &Lua, value: &LuaValue) -> Option<RigChoice> {
    match item_name(lua, value, "GameAvatarType")? {
        "R6" => Some(RigChoice::Fixed(RigType::R6)),
        "R15" => Some(RigChoice::Fixed(RigType::R15)),
        "PlayerChoice" => Some(RigChoice::PlayerChoice),
        _ => None,
    }
}

fn parse_body_table(lua: &Lua, table: &Table, method: &str, errors: &mut Vec<String>) -> RigChoice {
    let mut rig = RigChoice::Fixed(RigType::R15);
    for pair in table.pairs::<LuaValue, LuaValue>() {
        let Ok((name, value)) = pair else {
            continue;
        };
        let key = key_label(&name);
        if key == "AvatarType" {
            match body_rig(lua, &value) {
                Some(choice) => rig = choice,
                None => errors.push(value.as_string().map_or_else(
                    || "Invalid or unsupported AvatarBodyRules.AvatarType".into(),
                    |name| {
                        format!(
                            "{method}: avatarRules table AvatarBodyRules.AvatarType expects an \
                             Enum.GameAvatarType value, got the unknown name \"{}\"",
                            name.to_string_lossy()
                        )
                    },
                )),
            }
        } else {
            errors.push(if rule_settings::has_property("AvatarBodyRules", &key) {
                format!("Invalid or unsupported AvatarBodyRules.{key}")
            } else {
                format!(
                    "{method}: avatarRules table AvatarBodyRules.{key} is not a property of \
                     AvatarBodyRules"
                )
            });
        }
    }
    rig
}

fn parse_table(lua: &Lua, table: &Table, method: &str) -> ApiResult<SpawnRules> {
    let mut unknown = Vec::new();
    let mut rules_table = None;
    let mut saw_rules = false;
    for pair in table.pairs::<LuaValue, LuaValue>() {
        let (name, value) = pair?;
        let label = key_label(&name);
        if label == "AvatarRules" {
            saw_rules = true;
            if let LuaValue::Table(child) = value {
                rules_table = Some(child).filter(|c| !c.is_empty());
            }
        } else {
            unknown.push(format!(
                "{method}: avatarRules table '{label}' is not expected at the top level, which \
                 holds only an 'AvatarRules' key"
            ));
        }
    }
    unknown.sort();
    if !saw_rules {
        unknown.push(if unknown.is_empty() {
            format!(
                "{method}: avatarRules table expected a table with an 'AvatarRules' key naming at \
                 least one rules category"
            )
        } else {
            format!("{method}: avatarRules table has no 'AvatarRules' key")
        });
    } else if rules_table.is_none() {
        unknown.push(format!(
            "{method}: avatarRules table 'AvatarRules' must be a table naming at least one rules \
             category"
        ));
    }
    let Some(rules_table) = rules_table.filter(|_| unknown.is_empty()) else {
        return Err(ScriptError(unknown.join("\n")));
    };
    let mut errors = Vec::new();
    let mut rules = SpawnRules::default();
    for pair in rules_table.pairs::<LuaValue, LuaValue>() {
        let (name, value) = pair?;
        let label = key_label(&name);
        match label.as_str() {
            "AvatarBodyRules" => match value {
                LuaValue::Table(child) => {
                    rules.rig = parse_body_table(lua, &child, method, &mut errors);
                }
                _ => errors.push("Expected AvatarBodyRules table".into()),
            },
            "AvatarCollisionRules" => {
                rules.collision = category_table(lua, &value, &mut errors)?;
            }
            "AvatarAccessoryRules" => {
                rules.accessories = category_table(lua, &value, &mut errors)?;
            }
            "AvatarClothingRules" => {
                rules.clothing = category_table(lua, &value, &mut errors)?;
            }
            "AvatarAnimationRules" => {
                errors.push(format!("Unsupported AvatarRules category {label}"));
            }
            _ => errors.push(format!(
                "{method}: avatarRules table '{label}' is not a rules category; AvatarRules \
                 accepts only {CATEGORIES}"
            )),
        }
    }
    if !errors.is_empty() {
        errors.sort();
        return Err(ScriptError(errors.join(", ")));
    }
    Ok(rules)
}

fn category_table<C: Category>(
    lua: &Lua,
    value: &LuaValue,
    errors: &mut Vec<String>,
) -> mlua::Result<C> {
    if let LuaValue::Table(table) = value {
        rule_settings::from_table(lua, table, errors)
    } else {
        errors.push(format!("Expected {} table", C::CLASS));
        Ok(C::default())
    }
}

fn parse_instance(lua: &Lua, id: InstanceId, method: &str) -> ApiResult<SpawnRules> {
    let result = with_world(lua, |w| parse_instance_dom(&w.dom, id, method));
    result.map_err(|mut errors| {
        errors.sort();
        ScriptError(errors.join(", "))
    })
}

fn parse_instance_dom(dom: &Dom, id: InstanceId, method: &str) -> Result<SpawnRules, Vec<String>> {
    if !dom.is_a(id, "AvatarRules") {
        return Err(vec![NOT_RULES.into()]);
    }
    let children = dom.children(id);
    if children.is_empty() {
        return Err(vec![format!(
            "{method} got invalid avatarRules: AvatarRules carries no sub-rules children, so it \
             would apply nothing"
        )]);
    }
    let mut errors = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut rules = SpawnRules::default();
    for &child in children {
        let class = dom.class_name(child);
        if !matches!(
            class,
            "AvatarBodyRules"
                | "AvatarCollisionRules"
                | "AvatarAnimationRules"
                | "AvatarAccessoryRules"
                | "AvatarClothingRules"
        ) {
            errors.push(format!("Invalid or unsupported AvatarRules child {class}"));
            continue;
        }
        if seen.iter().any(|name| name == class) {
            errors.push(format!("Duplicate AvatarRules category {class}"));
            continue;
        }
        seen.push(class.to_owned());
        if !dom.children(child).is_empty() {
            errors.push(format!("AvatarRules category {class} cannot have children"));
            continue;
        }
        match class {
            "AvatarBodyRules" => {
                if let Some(choice) = body_instance(dom, child, &mut errors) {
                    rules.rig = choice;
                }
            }
            "AvatarCollisionRules" => {
                rules.collision = rule_settings::from_dom(dom, child, &mut errors);
            }
            "AvatarAccessoryRules" => {
                rules.accessories = rule_settings::from_dom(dom, child, &mut errors);
            }
            "AvatarClothingRules" => {
                rules.clothing = rule_settings::from_dom(dom, child, &mut errors);
            }
            _ => errors.push(format!("Unsupported AvatarRules category {class}")),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(rules)
}

fn body_instance(dom: &Dom, id: InstanceId, errors: &mut Vec<String>) -> Option<RigChoice> {
    let choice = match dom.enum_item_property(id, "AvatarType") {
        Some("R6") => RigChoice::Fixed(RigType::R6),
        Some("R15") => RigChoice::Fixed(RigType::R15),
        Some("PlayerChoice") => RigChoice::PlayerChoice,
        _ => {
            errors.push("Invalid or unsupported AvatarBodyRules.AvatarType".into());
            return None;
        }
    };
    for name in [
        "BuildMode",
        "ScaleMode",
        "CustomBuildBodyType",
        "CustomBuildHead",
        "CustomBuildHeight",
        "CustomBuildProportions",
        "CustomBuildWidth",
        "CustomWorldHeight",
    ] {
        if let Some(pid) = dom.property_id(id, name)
            && dom.is_set(id, pid)
        {
            errors.push(format!("Invalid or unsupported AvatarBodyRules.{name}"));
        }
    }
    for name in [
        "HeadOverride",
        "TorsoOverride",
        "LeftArmOverride",
        "RightArmOverride",
        "LeftLegOverride",
        "RightLegOverride",
    ] {
        if let Some(pid) = dom.property_id(id, name)
            && dom.is_set(id, pid)
            && dom.property(id, pid) != Some(Value::Int64(-1))
        {
            errors.push(format!("Invalid or unsupported AvatarBodyRules.{name}"));
        }
    }
    Some(choice)
}
