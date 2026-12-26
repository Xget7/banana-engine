//! Apply an AvatarRules tree. Validate before removing a previous
//! application. Unsupported settings must not silently discard a
//! character's settings.

use crate::characters_area::AT;
use glam::Vec3;
use mlua::{Lua, Value as LuaValue};
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{CFrame, Value, Vector3};

use super::player_rules::{self, SpawnRules};
use super::rule_settings::{Category, Setting};
use super::worn::Slot;
use super::{ApiResult, Args, Outcome, ScriptError, dressing, mutate, wearing, with_world};
use crate::runtime::world::World;

const FLAGS: [&str; 3] = ["CanCollide", "CanTouch", "CanQuery"];

const BODY_PARTS: [&str; 15] = [
    "Head",
    "UpperTorso",
    "LowerTorso",
    "LeftUpperArm",
    "LeftLowerArm",
    "LeftHand",
    "RightUpperArm",
    "RightLowerArm",
    "RightHand",
    "LeftUpperLeg",
    "LeftLowerLeg",
    "LeftFoot",
    "RightUpperLeg",
    "RightLowerLeg",
    "RightFoot",
];

#[derive(Debug)]
pub(super) struct Applied {
    rules: Collision,
    parts: Vec<InstanceId>,
    collider: Option<InstanceId>,
    hitbox: Option<InstanceId>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct DeathRules {
    single: bool,
    collide_on_death: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Detection {
    Parts,
    Collider,
    Hitbox,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Collision {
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

impl Category for Collision {
    const CLASS: &'static str = "AvatarCollisionRules";

    fn read(&mut self, name: &str, setting: Setting) -> Option<()> {
        match name {
            "CollisionMode" => {
                self.single = match setting.item()? {
                    "SingleCollider" => true,
                    "Default" | "Legacy" => false,
                    _ => return None,
                };
            }
            "BodyPartsCollidableOnDeath" => self.collide_on_death = setting.bool()?,
            "SingleColliderSize" => self.size = setting.dimensions()?,
            "HitboxSize" => self.hitbox = setting.finite()?,
            "TouchAndQueryDetectionMode" | "HitAndTouchDetectionMode" => {
                self.detection = match setting.item()? {
                    "UseParts" => Detection::Parts,
                    "UseCollider" => Detection::Collider,
                    "UseHitbox" => Detection::Hitbox,
                    _ => return None,
                };
            }
            _ => return None,
        }
        Some(())
    }
}

pub(super) fn apply(lua: &Lua, h: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (model, root) = with_world(lua, |w| {
        if w.is_client && !w.area[AT].looks.client_humanoids.contains(&h) {
            return Err(ScriptError(
                "A client may only apply avatar rules to a Humanoid it created".into(),
            ));
        }
        let dom = &w.dom;
        if !dom.is_ancestor_of(dom.root(), h) {
            return Err(ScriptError("AvatarSettings service not found".into()));
        }
        let model = dom
            .parent(h)
            .filter(|&m| dom.is_a(m, "Model"))
            .ok_or_else(|| ScriptError("Humanoid needs a character model".into()))?;
        let root = if dom.enum_item_property(h, "RigType") == Some("R15") {
            Some(
                dom.find_first_child(model, "HumanoidRootPart", false)
                    .filter(|&p| dom.is_a(p, "BasePart"))
                    .ok_or_else(|| {
                        ScriptError(
                            "Humanoid::ApplyAvatarRulesAsync() Humanoid has no HumanoidRootPart"
                                .into(),
                        )
                    })?,
            )
        } else {
            None
        };
        Ok((model, root))
    })?;
    let rules = match a.get(0) {
        LuaValue::Nil => SpawnRules::default(),
        rules => {
            check_rules(lua, a, rules)?;
            player_rules::parse_rules(lua, a, "Humanoid::ApplyAvatarRulesAsync()")?
        }
    };
    let missing = mutate(lua, |w| {
        let missing = replace_worn(w, model, &rules, root.is_some())?;
        if missing.is_empty() {
            rules.accessories.enforce(w, model)?;
        }
        apply_to(w, model, h, root, &rules.collision)?;
        Ok(missing)
    })?;
    if missing.is_empty() {
        return Outcome::ret(lua, ());
    }
    let thread = Some(lua.current_thread());
    dressing::start_with(
        lua,
        model,
        None,
        missing,
        thread,
        None,
        Some(rules.accessories),
    );
    Ok(Outcome::Yield)
}

fn check_rules(lua: &Lua, a: &Args, rules: &LuaValue) -> ApiResult<()> {
    let text = match rules {
        LuaValue::Table(tree) => match tree.get::<LuaValue>("AvatarRules")? {
            LuaValue::Table(rules) if !rules.is_empty() => return Ok(()),
            _ => {
                "Humanoid::ApplyAvatarRulesAsync(): avatarRules table 'AvatarRules' must be a table naming at least one rules category"
            }
        },
        _ => {
            let instance = a.instance(0).ok();
            if instance.is_some_and(|id| with_world(lua, |w| w.dom.is_a(id, "AvatarRules"))) {
                return Ok(());
            }
            "Argument 1 is invalid: expected an 'AvatarRules' instance or a table describing one"
        }
    };
    Err(ScriptError(text.into()))
}

fn replace_worn(
    w: &mut World,
    character: InstanceId,
    rules: &SpawnRules,
    r15: bool,
) -> Result<Vec<(Slot, i64)>, DomError> {
    let mut missing = Vec::new();
    for slot in rules.clothing.stripped(r15) {
        wearing::take_off(&mut w.dom, character, slot, None)?;
    }
    for (slot, id) in rules.overrides(r15) {
        let dom = &mut w.dom;
        let kept = w.area[AT].looks.put_on.get(&character).and_then(|worn| {
            worn.iter()
                .find(|&&(s, i, instance)| {
                    (s, i) == (slot, id) && dom.parent(instance) == Some(character)
                })
                .map(|&(_, _, instance)| instance)
        });
        if !matches!(slot, Slot::SHIRT | Slot::PANTS | Slot::GRAPHIC) {
            wearing::take_off(dom, character, slot, kept)?;
        }
        if id > 0 && kept.is_none() {
            missing.push((slot, id));
        }
    }
    if let Some(worn) = w.area[AT].looks.put_on.get_mut(&character) {
        worn.retain(|&(_, _, instance)| !w.dom.is_destroyed(instance));
    }
    Ok(missing)
}

pub(super) fn can_collide_on_death(lua: &Lua, h: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let part = a.instance(0)?;
    let fallback = match a.get(1) {
        LuaValue::Integer(n) => *n != 0,
        LuaValue::Number(n) => *n != 0.0,
        LuaValue::Nil => return Err(a.missing(1)),
        LuaValue::Boolean(value) => *value,
        value => return Err(crate::runtime::ctx::args::cast_error(value, "bool")),
    };
    let value = with_world(lua, |w| -> ApiResult<bool> {
        let dom = &w.dom;
        if !dom.is_a(part, "BasePart") {
            return Err(ScriptError(
                "Argument 1 is invalid: expected 'BasePart' instance type".into(),
            ));
        }
        if dom.enum_item_property(h, "RigType") != Some("R15") {
            return Ok(fallback);
        }
        let Some(model) = dom.parent(h).filter(|&m| dom.is_a(m, "Model")) else {
            return Ok(fallback);
        };
        if dom.parent(part) != Some(model) {
            return Ok(fallback);
        }
        let rules = w.area[AT].looks.death_rules.get(&h).copied();
        match dom.name(part) {
            "HumanoidRootPart" => Ok(match rules {
                Some(DeathRules {
                    single,
                    collide_on_death,
                }) if single || !collide_on_death => false,
                _ => fallback,
            }),
            name if BODY_PARTS.contains(&name) => Ok(match rules {
                Some(DeathRules {
                    single: true,
                    collide_on_death,
                }) => collide_on_death,
                Some(DeathRules {
                    collide_on_death: false,
                    ..
                }) => false,
                _ => fallback,
            }),
            _ => Ok(fallback),
        }
    })?;
    Outcome::ret(lua, value)
}

pub(super) fn apply_to(
    w: &mut World,
    model: InstanceId,
    h: InstanceId,
    root: Option<InstanceId>,
    rules: &Collision,
) -> Result<(), DomError> {
    let dom = &mut w.dom;
    if let Some(previous) = w.area[AT].looks.colliders.remove(&h) {
        previous.restore(dom)?;
    }
    set_uses_collider(dom, h, root.is_some() && rules.single)?;
    if root.is_some() && (rules.single || !rules.collide_on_death) {
        w.area[AT].looks.death_rules.insert(
            h,
            DeathRules {
                single: rules.single,
                collide_on_death: rules.collide_on_death,
            },
        );
    } else {
        w.area[AT].looks.death_rules.remove(&h);
    }
    if (rules.single || !rules.collide_on_death)
        && let Some(root) = root
    {
        w.area[AT]
            .looks
            .colliders
            .insert(h, install(dom, model, root, rules)?);
    }
    Ok(())
}

fn set_uses_collider(dom: &mut Dom, h: InstanceId, used: bool) -> Result<(), DomError> {
    if dom.bool_property(h, "UsesAvatarCollider") != Some(used) {
        dom.set_property_by_name(h, "UsesAvatarCollider", Value::Bool(used))?;
    }
    Ok(())
}

fn flags(dom: &mut Dom, id: InstanceId, values: [bool; 3]) -> Result<(), DomError> {
    for (key, value) in FLAGS.into_iter().zip(values) {
        dom.set_property_by_name(id, key, Value::Bool(value))?;
    }
    Ok(())
}

impl Applied {
    pub(super) fn single(&self) -> bool {
        self.rules.single
    }

    pub(super) fn died(self, dom: &mut Dom, h: InstanceId) -> Result<(), DomError> {
        let collide = self.rules.collide_on_death;
        self.restore(dom)?;
        let anchored = dom
            .parent(h)
            .and_then(|model| super::root_part(dom, model))
            .is_some_and(|root| dom.bool_property(root, "Anchored") == Some(true));
        if !anchored {
            set_uses_collider(dom, h, false)?;
        }
        if dom.bool_property(h, "BreakJointsOnDeath") == Some(false) {
            return Ok(());
        }
        let Some(model) = dom.parent(h) else {
            return Ok(());
        };
        for part in dom.children(model).to_vec() {
            let root = dom.name(part) == "HumanoidRootPart" && dom.is_a(part, "BasePart");
            if root || super::body::limb_name(dom, part) != "Unknown" {
                dom.set_property_by_name(part, "CanCollide", Value::Bool(!root && collide))?;
            }
        }
        Ok(())
    }

    fn restore(mut self, dom: &mut Dom) -> Result<(), DomError> {
        for id in self.collider.into_iter().chain(self.hitbox) {
            if !dom.is_destroyed(id) {
                dom.destroy(id)?;
            }
        }
        self.release(dom)
    }

    pub(super) fn release(&mut self, dom: &mut Dom) -> Result<(), DomError> {
        for part in std::mem::take(&mut self.parts) {
            if !dom.is_destroyed(part) {
                let collides = matches!(
                    dom.name(part),
                    "HumanoidRootPart" | "UpperTorso" | "LowerTorso"
                );
                flags(dom, part, [collides, true, true])?;
            }
        }
        Ok(())
    }

    pub(super) fn cover(&mut self, dom: &mut Dom, model: InstanceId) -> Result<(), DomError> {
        if !self.rules.single {
            return Ok(());
        }
        let Some(root) = super::root_part(dom, model) else {
            return Ok(());
        };
        let own = [self.collider, self.hitbox];
        self.parts = cover(dom, model, root, &self.rules, own)?;
        let at = dom
            .cframe_property(root, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        for part in own.into_iter().flatten() {
            let Some(size) = dom.vector3_property(part, "Size") else {
                continue;
            };
            let offset = offset(dom, model, root, size);
            dom.set_property_by_name(part, "CFrame", Value::CFrame(at * offset))?;
            if let Some(weld) = dom.find_first_child_of_class(part, "Weld") {
                dom.set_property_by_name(weld, "C0", Value::CFrame(offset))?;
            }
        }
        Ok(())
    }
}

fn offset(dom: &Dom, model: InstanceId, root: InstanceId, size: Vec3) -> CFrame {
    let root_size = dom.vector3_property(root, "Size").unwrap_or(Vec3::ZERO);
    let stand = dom
        .find_first_child_of_class(model, "Humanoid")
        .map_or(0.0, |h| {
            super::movement::standing_height(dom, h, model, root_size)
        });
    CFrame::from_position(Vec3::Y * (size.y * 0.5 - stand))
}

fn cover(
    dom: &mut Dom,
    model: InstanceId,
    root: InstanceId,
    rules: &Collision,
    own: [Option<InstanceId>; 2],
) -> Result<Vec<InstanceId>, DomError> {
    let mut parts = Vec::new();
    for part in dom.children(model).to_vec() {
        if !dom.is_a(part, "BasePart") || own.contains(&Some(part)) {
            continue;
        }
        if part != root && !BODY_PARTS.contains(&dom.name(part)) {
            continue;
        }
        parts.push(part);
        let detect = part != root && rules.detection == Detection::Parts;
        flags(dom, part, [false, detect, detect])?;
    }
    let detect = rules.detection == Detection::Parts;
    for handle in super::body::accessory_handles(dom, model) {
        flags(dom, handle, [false, detect, detect])?;
    }
    Ok(parts)
}

fn install(
    dom: &mut Dom,
    model: InstanceId,
    root: InstanceId,
    rules: &Collision,
) -> Result<Applied, DomError> {
    if !rules.single {
        return Ok(Applied {
            rules: *rules,
            parts: Vec::new(),
            collider: None,
            hitbox: None,
        });
    }
    let at = dom
        .cframe_property(root, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    let parts = cover(dom, model, root, rules, [None; 2])?;
    let mut create = |name: &str, size: Vec3, collide: bool, detect: bool| {
        let p = dom.create_by_name("Part")?;
        dom.set_name(p, name.to_owned())?;
        let offset = offset(dom, model, root, size);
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
        rules: *rules,
        parts,
        collider: Some(collider),
        hitbox,
    })
}
