//! Apply the collision category of an AvatarRules tree. Validate before
//! removing a previous application. Unsupported categories must not
//! silently discard a character's settings.

use glam::Vec3;
use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{CFrame, Value, Vector3};

use super::{ApiResult, Args, Outcome, ScriptError, mutate, with_world};
use crate::runtime::ctx::convert::from_lua_vector;
use crate::types::enums::item_name;

const FLAGS: [&str; 3] = ["CanCollide", "CanTouch", "CanQuery"];

#[derive(Debug)]
pub(super) struct Applied {
    parts: Vec<(InstanceId, [bool; 3])>,
    collider: Option<InstanceId>,
    collide_on_death: bool,
    hitbox: Option<InstanceId>,
}

#[derive(Clone, Copy, PartialEq)]
enum Detection {
    Parts,
    Collider,
    Hitbox,
}

struct Collision {
    single: bool,
    collide_on_death: bool,
    detection: Detection,
    size: Vec3,
    hitbox: Vec3,
}

impl Default for Collision {
    fn default() -> Self {
        Self {
            single: false,
            collide_on_death: true,
            detection: Detection::Parts,
            size: Vec3::new(2., 3., 1.),
            hitbox: Vec3::new(2., 5.5, 1.),
        }
    }
}

fn dimension(value: &LuaValue) -> Option<Vec3> {
    let LuaValue::Vector(v) = value else {
        return None;
    };
    let size = from_lua_vector(*v).0;
    (size.is_finite() && size.min_element() > 0.).then_some(size)
}

fn detection(value: &LuaValue) -> Option<Detection> {
    // Creator Hub's TouchAndQueryDetectionMode extends 0.744's
    // HitAndTouchDetectionMode with a third, independent hitbox.
    match value {
        LuaValue::String(s) => match s.to_str().ok()?.as_ref() {
            "UseParts" => Some(Detection::Parts),
            "UseCollider" => Some(Detection::Collider),
            "UseHitbox" => Some(Detection::Hitbox),
            _ => None,
        },
        LuaValue::Integer(0) | LuaValue::Number(0.) => Some(Detection::Parts),
        LuaValue::Integer(1) | LuaValue::Number(1.) => Some(Detection::Collider),
        LuaValue::Integer(2) | LuaValue::Number(2.) => Some(Detection::Hitbox),
        _ => None,
    }
}

impl Collision {
    fn read(&mut self, lua: &Lua, key: &str, value: &LuaValue) -> Option<()> {
        match key {
            "CollisionMode" => {
                if matches!(value, LuaValue::Number(n) if n.fract() != 0.) {
                    return None;
                }
                self.single = match item_name(lua, value, "AvatarSettingsCollisionMode")? {
                    "SingleCollider" => true,
                    "Default" => false,
                    _ => return None,
                };
            }
            "BodyPartsCollidableOnDeath" => self.collide_on_death = value.as_boolean()?,
            "SingleColliderSize" => self.size = dimension(value)?,
            "HitboxSize" => self.hitbox = dimension(value)?,
            "TouchAndQueryDetectionMode" => self.detection = detection(value)?,
            "HitAndTouchDetectionMode" => {
                self.detection =
                    match item_name(lua, value, "AvatarSettingsHitAndTouchDetectionMode")? {
                        "UseParts" => Detection::Parts,
                        "UseCollider" => Detection::Collider,
                        _ => return None,
                    }
            }
            _ => return None,
        }
        Some(())
    }

    fn table(lua: &Lua, table: &Table) -> ApiResult<Self> {
        let mut collision = Self::default();
        let mut errors = Vec::new();
        let mut level = table.clone();
        for key in ["AvatarRules", "AvatarCollisionRules"] {
            let mut next = None;
            for pair in level.pairs::<LuaValue, LuaValue>() {
                let (name, value) = pair?;
                let label = name.as_string().map_or_else(
                    || name.type_name().to_owned(),
                    mlua::LuaString::to_string_lossy,
                );
                if let LuaValue::Table(child) = value
                    && label == key
                {
                    next = Some(child);
                } else {
                    errors.push(format!("Invalid or unsupported rule {label}"));
                }
            }
            let Some(child) = next else {
                errors.push(format!("Expected {key} table"));
                return Err(ScriptError(errors.join(", ")));
            };
            level = child;
        }
        for pair in level.pairs::<LuaValue, LuaValue>() {
            let (name, value) = pair?;
            let key = name.as_string().map_or_else(
                || name.type_name().to_owned(),
                mlua::LuaString::to_string_lossy,
            );
            if collision.read(lua, &key, &value).is_none() {
                errors.push(format!("Invalid or unsupported AvatarCollisionRules.{key}"));
            }
        }
        if !errors.is_empty() {
            errors.sort();
            return Err(ScriptError(errors.join(", ")));
        }
        Ok(collision)
    }

    fn tree(dom: &Dom, id: InstanceId) -> ApiResult<Self> {
        let [category] = dom.children(id) else {
            return Err(ScriptError(
                "Expected one AvatarCollisionRules child".into(),
            ));
        };
        if !dom.is_a(id, "AvatarRules")
            || !dom.is_a(*category, "AvatarCollisionRules")
            || !dom.children(*category).is_empty()
        {
            return Err(ScriptError(
                "Invalid or unsupported AvatarRules tree".into(),
            ));
        }
        let single = match dom.enum_item_property(*category, "CollisionMode") {
            Some("SingleCollider") => true,
            Some("Default") => false,
            _ => {
                return Err(ScriptError(
                    "Unsupported AvatarCollisionRules.CollisionMode".into(),
                ));
            }
        };
        let mut rules = Self {
            single,
            ..Self::default()
        };
        if let Some(size) = dom.vector3_property(*category, "SingleColliderSize") {
            if !size.is_finite() || size.min_element() <= 0. {
                return Err(ScriptError("Invalid SingleColliderSize".into()));
            }
            rules.size = size;
        }
        if dom.enum_item_property(*category, "HitAndTouchDetectionMode") == Some("UseCollider") {
            rules.detection = Detection::Collider;
        }
        Ok(rules)
    }
}

pub(super) fn apply(lua: &Lua, h: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (model, root) = with_world(lua, |w| {
        if w.is_client && !w.looks.client_humanoids.contains(&h) {
            return Err(ScriptError(
                "A client may only apply avatar rules to a Humanoid it created".into(),
            ));
        }
        let dom = &w.dom;
        let model = dom
            .parent(h)
            .filter(|&m| dom.is_a(m, "Model"))
            .ok_or_else(|| ScriptError("Humanoid needs a character model".into()))?;
        let root = if dom.enum_item_property(h, "RigType") == Some("R15") {
            Some(
                dom.find_first_child(model, "HumanoidRootPart", false)
                    .filter(|&p| dom.is_a(p, "BasePart"))
                    .ok_or_else(|| ScriptError("R15 character has no HumanoidRootPart".into()))?,
            )
        } else {
            None
        };
        Ok((model, root))
    })?;
    let rules = match a.get(0) {
        LuaValue::Nil => Collision::default(),
        LuaValue::Table(table) => Collision::table(lua, table)?,
        _ => {
            let id = a.instance(0)?;
            with_world(lua, |w| Collision::tree(&w.dom, id))?
        }
    };
    mutate(lua, |w| {
        let dom = &mut w.dom;
        if let Some(previous) = w.looks.colliders.remove(&h) {
            previous.restore(dom)?;
        }
        if (rules.single || !rules.collide_on_death)
            && let Some(root) = root
        {
            w.looks
                .colliders
                .insert(h, install(dom, model, root, &rules)?);
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn flags(dom: &mut Dom, id: InstanceId, values: [bool; 3]) -> Result<(), DomError> {
    for (key, value) in FLAGS.into_iter().zip(values) {
        dom.set_property_by_name(id, key, Value::Bool(value))?;
    }
    Ok(())
}

impl Applied {
    pub(super) fn died(self, dom: &mut Dom, h: InstanceId) -> Result<(), DomError> {
        let collide = self.collide_on_death;
        self.restore(dom)?;
        if dom.bool_property(h, "BreakJointsOnDeath") == Some(false) {
            return Ok(());
        }
        let Some(model) = dom.parent(h) else {
            return Ok(());
        };
        for part in dom.children(model).to_vec() {
            let root = dom.name(part) == "HumanoidRootPart" && dom.is_a(part, "BasePart");
            if root || super::body::limb_name(dom, h, part) != "Unknown" {
                dom.set_property_by_name(part, "CanCollide", Value::Bool(!root && collide))?;
            }
        }
        Ok(())
    }

    fn restore(self, dom: &mut Dom) -> Result<(), DomError> {
        for id in self.collider.into_iter().chain(self.hitbox) {
            if !dom.is_destroyed(id) {
                dom.destroy(id)?;
            }
        }
        for (part, values) in self.parts {
            if !dom.is_destroyed(part) {
                flags(dom, part, values)?;
            }
        }
        Ok(())
    }
}

fn install(
    dom: &mut Dom,
    model: InstanceId,
    root: InstanceId,
    rules: &Collision,
) -> Result<Applied, DomError> {
    let mut parts = Vec::new();
    if !rules.single {
        return Ok(Applied {
            parts,
            collider: None,
            hitbox: None,
            collide_on_death: rules.collide_on_death,
        });
    }
    let at = dom
        .cframe_property(root, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    let relative = at.inverse();
    let mut top = 0f32;
    let mut bottom = 0f32;
    for part in dom.descendants(model) {
        if !dom.is_a(part, "BasePart") {
            continue;
        }
        if dom.parent(part) == Some(model)
            && let (Some(cf), Some(size)) = (
                dom.cframe_property(part, "CFrame"),
                dom.vector3_property(part, "Size"),
            )
        {
            let cf = relative * cf;
            let reach = cf.box_reach(size).y;
            top = top.max(cf.position.y + reach);
            bottom = bottom.min(cf.position.y - reach);
        }
        let previous = FLAGS.map(|key| dom.bool_property(part, key).unwrap_or(true));
        parts.push((part, previous));
        let detect = rules.detection == Detection::Parts;
        flags(dom, part, [false, detect, detect])?;
    }
    let mut create = |name: &str, size: Vec3, collide: bool, detect: bool| {
        let p = dom.create_by_name("Part")?;
        dom.set_name(p, name.to_owned())?;
        let offset = CFrame::from_position(Vec3::Y * ((top - size.y).max(bottom) + size.y * 0.5));
        dom.set_property_by_name(p, "CFrame", Value::CFrame(at * offset))?;
        dom.set_property_by_name(p, "Size", Value::Vector3(Vector3(size)))?;
        dom.set_property_by_name(p, "Transparency", Value::Float32(1.0))?;
        dom.set_property_by_name(p, "Massless", Value::Bool(true))?;
        flags(dom, p, [collide, detect, detect])?;
        let weld = dom.create_by_name("Weld")?;
        dom.set_property_by_name(weld, "Part0", Value::Ref(Some(root.to_ref())))?;
        dom.set_property_by_name(weld, "Part1", Value::Ref(Some(p.to_ref())))?;
        dom.set_property_by_name(weld, "C0", Value::CFrame(offset))?;
        dom.set_parent(weld, Some(p))?;
        dom.set_parent(p, Some(model))?;
        Ok::<_, DomError>(p)
    };
    let collider = create(
        "CollisionPart",
        rules.size,
        true,
        rules.detection == Detection::Collider,
    )?;
    let hitbox = (rules.detection == Detection::Hitbox)
        .then(|| create("HitboxPart", rules.hitbox, false, true))
        .transpose()?;
    Ok(Applied {
        parts,
        collider: Some(collider),
        hitbox,
        collide_on_death: rules.collide_on_death,
    })
}
