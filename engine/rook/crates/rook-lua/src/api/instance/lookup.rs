use super::*;
use crate::api::methods::instances::internal_services;

/// Read and write security of a property, from the member list.
pub(super) fn property_security(owner: &str, name: &str) -> [Security; 2] {
    let security = members()
        .classes
        .get(owner)
        .and_then(|c| c.property_security.get(name))
        .copied()
        .unwrap_or([Security::None; 2]);
    match (owner, name) {
        ("Workspace", "AuthorityMode") => [Security::None, security[1]],
        _ if opened(owner, name) => [Security::None; 2],
        _ => security,
    }
}

fn opened(owner: &str, name: &str) -> bool {
    matches!(
        (owner, name),
        (
            "AnimationNodeDefinition" | "AnimationValueNodeDefinition",
            "NodeId"
        ) | (
            "BoxHandleAdornment"
                | "ConeHandleAdornment"
                | "CylinderHandleAdornment"
                | "ImageHandleAdornment"
                | "PyramidHandleAdornment"
                | "SphereHandleAdornment",
            "DoubleSided",
        )
    )
}

/// Who is running code, which decides the members it reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Identity {
    /// Game scripts: `None` security only.
    Game,
    /// Roblox's own CoreScripts and the modules they require (code that
    /// came compiled), which also reach Plugin, LocalUser and RobloxScript
    /// members (creator-docs SecurityCapabilities: CoreScripts hold
    /// RobloxScript).
    Core,
}

pub(super) fn allowed(sec: Security, identity: Identity) -> bool {
    match identity {
        Identity::Game => sec == Security::None,
        Identity::Core => !matches!(
            sec,
            Security::RobloxSecurity | Security::NotAccessibleSecurity
        ),
    }
}

/// Whether a member the game identity found needs a higher one: it was
/// denied, or is a property it may not use this way (`write`).
pub(super) fn needs_core(member: Option<Member>, write: bool) -> bool {
    match member {
        Some(Member::Denied { .. } | Member::Locked(_)) => true,
        Some(Member::Property(p)) => !allowed(p.security[usize::from(write)], Identity::Game),
        Some(Member::Untyped { security, .. }) => {
            !allowed(security[usize::from(write)], Identity::Game)
        }
        _ => false,
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PropInfo {
    /// The canonical property (aliases resolved).
    pub(super) name: &'static str,
    pub(super) id: PropertyId,
    pub(super) enum_id: Option<EnumId>,
    pub(super) scriptability: Scriptability,
    pub(super) flags: PropertyFlags,
    pub(super) security: [Security; 2],
    pub(super) required_capability: Option<&'static str>,
    pub(super) write_capability: Option<&'static str>,
}

impl PropInfo {
    pub(super) fn read_only(&self) -> bool {
        self.flags.read_only || self.scriptability == Scriptability::Read
    }
}

/// What a key names on a class.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Member {
    Property(PropInfo),
    Method {
        owner: &'static str,
        name: &'static str,
        preferred: Option<&'static str>,
    },
    /// An event, by its canonical name.
    Event {
        name: &'static str,
        capability: Option<&'static str>,
    },
    /// A callback (`OnInvoke`): scripts can set it but not read it.
    Callback(&'static str),
    Locked([Security; 2]),
    Untyped {
        security: [Security; 2],
        value_type: &'static str,
        read_only: bool,
    },
    /// A method or event the game identity can't reach.
    Denied {
        verb: &'static str,
        security: Security,
    },
}

/// Every member of a class by name, resolved the way Roblox looks keys up:
/// properties, then methods and events from the class up through its
/// superclasses, then callbacks.
pub(crate) type MemberTable = FxHashMap<&'static str, Member>;

/// Build a class's member table as `identity` sees it. `known` is false
/// for instances of classes the database doesn't have, which get no
/// properties.
pub(super) fn member_table(class: ClassId, known: bool, identity: Identity) -> MemberTable {
    let allowed = |sec| allowed(sec, identity);
    let db = database();
    let mut table = MemberTable::default();
    if known {
        for &pid in &db.class(class).all_properties {
            let name = db.property(pid).name;
            // The most derived declaration of a name wins.
            let Some(p) = db.find_property(class, name) else {
                continue;
            };
            if !rook_reflection::is_member(db.class(p.owner).name, p.name) {
                continue;
            }
            let security = property_security(db.class(p.owner).name, p.name);
            // What only the engine reaches isn't a member at all, so a child
            // of that name is found (conformance case
            // `instance/locked_member_children`).
            if (p.flags.not_scriptable || p.flags.hidden)
                && matches!(
                    security[0],
                    Security::RobloxSecurity | Security::NotAccessibleSecurity
                )
            {
                continue;
            }
            // rbx-dom's database calls the properties only Roblox's own
            // code reaches (`UserGameSettings.MasterVolume`) not
            // scriptable; the API dump's security says who reaches them.
            let [required_capability, mut write_capability] =
                property_capabilities(db.class(p.owner).name, p.name);
            write_capability = rook_reflection::write_capability(db.class(p.owner).name, p.name)
                .or(write_capability);
            let scriptability = match p.scriptability {
                Scriptability::None if required_capability.or(write_capability).is_some() => {
                    Scriptability::ReadWrite
                }
                Scriptability::None
                    if opened(db.class(p.owner).name, p.name)
                        || (!p.flags.not_scriptable
                            && (security != [Security::None; 2] || !p.flags.hidden)) =>
                {
                    if p.flags.read_only {
                        Scriptability::Read
                    } else {
                        Scriptability::ReadWrite
                    }
                }
                Scriptability::None => continue,
                s => s,
            };
            // Aliases read and write their canonical property, but keep
            // their own scriptability (`size` is an alias scripts can't use).
            let canonical = db.find_canonical_property(class, name).unwrap_or(p);
            let canonical = capitalized_twin(class, canonical).unwrap_or(canonical);
            table.insert(
                name,
                Member::Property(PropInfo {
                    name: canonical.name,
                    id: canonical.id,
                    enum_id: match canonical.ty {
                        PropertyType::Enum(e) => Some(e),
                        PropertyType::Value(_) => None,
                    },
                    scriptability,
                    flags: p.flags,
                    security,
                    required_capability,
                    write_capability,
                }),
            );
        }
    }
    let chain = || {
        db.superclasses(class)
            .filter_map(|c| Some((c.name, members().classes.get(c.name)?)))
    };
    for (owner, m) in chain() {
        for p in rook_reflection::UNTYPED_PROPERTIES {
            if p.class == owner {
                let security = property_security(p.class, p.name);
                table.insert(
                    p.name,
                    if security.into_iter().any(allowed) {
                        Member::Untyped {
                            security,
                            value_type: p.value_type,
                            read_only: p.read_only,
                        }
                    } else {
                        Member::Locked(security)
                    },
                );
            }
        }
        for f in &m.functions {
            table
                .entry(f.name.as_str())
                .or_insert(if allowed(f.security) {
                    Member::Method {
                        owner,
                        name: f.name.as_str(),
                        preferred: f.preferred.as_deref(),
                    }
                } else {
                    Member::Denied {
                        verb: "call",
                        security: f.security,
                    }
                });
        }
        for e in &m.events {
            let member = if allowed(e.security) {
                // Deprecated lowercase spellings (`childAdded`) are the same signal.
                let lowercase = e.name.starts_with(|c: char| c.is_ascii_lowercase());
                let canonical = m
                    .events
                    .iter()
                    .find(|o| lowercase && o.name != e.name && o.name.eq_ignore_ascii_case(&e.name))
                    .map_or(e.name.as_str(), |o| o.name.as_str());
                Member::Event {
                    name: canonical,
                    capability: e.capability.map(Capability::name),
                }
            } else {
                Member::Denied {
                    verb: "access",
                    security: e.security,
                }
            };
            table.entry(e.name.as_str()).or_insert(member);
        }
    }
    for (_, m) in chain() {
        for cb in &m.callbacks {
            table
                .entry(cb.name.as_str())
                .or_insert(if allowed(cb.security) {
                    Member::Callback(cb.name.as_str())
                } else {
                    Member::Locked([cb.security; 2])
                });
        }
    }
    // Documented after Rook's 0.744 API snapshot (release notes 743) and
    // absent from its member dump, so scripts reach them here.
    if database().class(class).name == "RunService" {
        for name in ["BindToAnimationParallel", "BindToSimulationParallel"] {
            table.entry(name).or_insert(Member::Method {
                owner: "RunService",
                name,
                preferred: None,
            });
        }
    }
    // Creator Hub documents HapticEffect:GetWaveformKeys(), but Rook's 0.744
    // member dump omits it, so scripts reach it here.
    if database().class(class).name == "HapticEffect" {
        table.entry("GetWaveformKeys").or_insert(Member::Method {
            owner: "HapticEffect",
            name: "GetWaveformKeys",
            preferred: None,
        });
    }
    if database().class(class).name == "SerializationService" {
        for name in ["SerializeValue", "DeserializeValue"] {
            table.entry(name).or_insert(Member::Method {
                owner: "SerializationService",
                name,
                preferred: None,
            });
        }
    }
    if database().class(class).name == "Humanoid" {
        table
            .entry("GetCanCollideOnDeath")
            .or_insert(Member::Method {
                owner: "Humanoid",
                name: "GetCanCollideOnDeath",
                preferred: None,
            });
    }
    if database().class(class).name == "StarterPlayer" {
        for name in [
            "GetLoadCharacterLayeredClothing",
            "SetLoadCharacterLayeredClothing",
        ] {
            table.entry(name).or_insert(Member::Method {
                owner: "StarterPlayer",
                name,
                preferred: None,
            });
        }
    }
    table
}

pub(super) fn method_capability(owner: &str, name: &str) -> Option<&'static str> {
    match (owner, name) {
        (
            "StarterPlayer",
            "GetLoadCharacterLayeredClothing" | "SetLoadCharacterLayeredClothing",
        ) => Some(Capability::PluginOrOpenCloud),
        _ => {
            members()
                .classes
                .get(owner)?
                .functions
                .iter()
                .find(|f| f.name == name)?
                .capability
        }
    }
    .map(Capability::name)
}

fn property_capabilities(owner: &str, name: &str) -> [Option<&'static str>; 2] {
    if let ("VoiceChatService", "EnableDefaultVoice" | "UseAudioApi") = (owner, name) {
        return [Some(Capability::PluginOrOpenCloud.name()); 2];
    }
    members()
        .classes
        .get(owner)
        .and_then(|c| c.property_capabilities.get(name))
        .map_or([None; 2], |pair| pair.map(|c| c.map(Capability::name)))
}

/// The capitalized property a deprecated lowercase spelling stands for
/// (`className`, `Mouse.hit`, `Sound.isPlaying`). The API lists both as
/// separate properties; scripts get the same value from either
/// (Inference: the API marks the lowercase one deprecated, and old
/// scripts rely on it).
fn capitalized_twin(
    class: ClassId,
    p: &'static rook_reflection::Property,
) -> Option<&'static rook_reflection::Property> {
    let db = database();
    if !p.name.starts_with(|c: char| c.is_ascii_lowercase()) {
        return None;
    }
    let twin = db
        .class(class)
        .all_properties
        .iter()
        .map(|&id| db.property(id))
        .find(|q| {
            q.name != p.name
                && q.name.starts_with(|c: char| c.is_ascii_uppercase())
                && q.name.eq_ignore_ascii_case(p.name)
        })?;
    db.find_canonical_property(class, twin.name)
}

/// What `key` names on an instance's class for the running code, if
/// anything (`write`: for assigning it), and who that code is.
pub(crate) fn find_member(
    lua: &Lua,
    id: InstanceId,
    key: &str,
    write: bool,
) -> (Option<Member>, Identity) {
    let c = ctx(lua);
    let found = find_member_in(&c, id, key, Identity::Game).map(|(_, m)| m);
    if needs_core(found, write) && crate::api::scripts::caller_is_core(lua) {
        let core = find_member_in(&c, id, key, Identity::Core).map(|(_, m)| m);
        return (core, Identity::Core);
    }
    (found, Identity::Game)
}

/// [`find_member`] for one identity, with the context already fetched
/// (fetching it costs as much as a lookup, and `inst.Key` needs it
/// several times). Also gives the member table's own (static) copy of
/// the key.
pub(super) fn find_member_in(
    c: &Ctx,
    id: InstanceId,
    key: &str,
    identity: Identity,
) -> Option<(&'static str, Member)> {
    let (class, known) = c
        .world
        .borrow()
        .dom
        .get(id)
        .map(|i| (i.class, i.unknown_class.is_none()))?;
    let found = |table: &MemberTable| table.get_key_value(key).map(|(k, m)| (*k, *m));
    if let Some(table) = c.member_tables.borrow().get(&(class, known, identity)) {
        return found(table);
    }
    let table = member_table(class, known, identity);
    let result = found(&table);
    c.member_tables
        .borrow_mut()
        .insert((class, known, identity), table);
    result
}

/// Runtime-only property values set by engine Luau code (for example
/// `Tween.TweenInfo`, whose type isn't a stored value type).
fn runtime_properties(lua: &Lua) -> mlua::Result<mlua::Table> {
    let c = ctx(lua);
    if let Some(t) = &*c.runtime_props.borrow() {
        return Ok(t.clone());
    }
    let t = lua.create_table()?;
    *c.runtime_props.borrow_mut() = Some(t.clone());
    Ok(t)
}

pub(crate) fn set_runtime_property(
    lua: &Lua,
    id: InstanceId,
    name: &str,
    value: LuaValue,
) -> mlua::Result<()> {
    let all = runtime_properties(lua)?;
    ctx(lua).runtime_prop_ids.borrow_mut().insert(id);
    let own = match all.raw_get::<Option<mlua::Table>>(key_of(id))? {
        Some(own) => own,
        None => {
            let own = lua.create_table()?;
            all.raw_set(key_of(id), own.clone())?;
            own
        }
    };
    own.raw_set(name, value)
}

pub(super) fn runtime_property(
    c: &Ctx,
    id: InstanceId,
    key: &str,
) -> mlua::Result<Option<LuaValue>> {
    if !c.runtime_prop_ids.borrow().contains(&id) {
        return Ok(None);
    }
    let Some(all) = c.runtime_props.borrow().clone() else {
        return Ok(None);
    };
    match all.raw_get::<Option<mlua::Table>>(key_of(id))? {
        Some(t) => Ok(t.raw_get::<Option<LuaValue>>(key)?),
        None => Ok(None),
    }
}

/// `inst[key]` for scripts; whether it's a method (the same function for
/// every instance of the class, so the caller may cache it); and, for a
/// plain stored property, the member id [`fast_read`] reads it by.
pub(crate) fn get_member(
    lua: &Lua,
    id: InstanceId,
    key: &str,
) -> ApiResult<(LuaValue, bool, Option<u32>)> {
    let c = ctx(lua);
    if let Some(v) = runtime_property(&c, id, key)? {
        return Ok((crate::types::tween_info::own_copy(lua, v)?, false, None));
    }
    // `className` is the deprecated lowercase name.
    if matches!(key, "ClassName" | "className") {
        let name = with_world(lua, |w| w.dom.class_name(id).to_owned());
        return Ok((LuaValue::String(lua.create_string(name)?), false, None));
    }
    // ServerRegion arrived in version 747, after the pinned 0.744
    // reflection snapshot. Rook's local DataModel has no datacenter region,
    // so it reads as the documented empty string.
    if key == "ServerRegion" && with_world(lua, |w| w.dom.is_a(id, "DataModel")) {
        return Ok((LuaValue::String(lua.create_string("")?), false, None));
    }
    if key == "User"
        && let Some(user) = with_world(lua, |w| crate::types::user::LUser::of_player(w, id))
    {
        return Ok((mlua::IntoLua::into_lua(user, lua)?, false, None));
    }
    let mut found = find_member_in(&c, id, key, Identity::Game);
    // Members CoreScripts reach aren't cached for the class (as a method
    // or a fast read), or game scripts would reach them too.
    let identity =
        if needs_core(found.map(|(_, m)| m), false) && crate::api::scripts::caller_is_core(lua) {
            found = find_member_in(&c, id, key, Identity::Core);
            Identity::Core
        } else {
            Identity::Game
        };
    let member = found.map(|(_, m)| m);
    let method = matches!(member, Some(Member::Method { .. })) && identity == Identity::Game;
    let mut fast = None;
    let value = match member {
        Some(Member::Property(p)) => {
            check_read(lua, key, p, identity)?;
            if PLACE_READS.contains(&p.name) {
                let attachment = with_world(lua, |w| w.dom.is_a(id, "Attachment"));
                let part = with_world(lua, |w| w.dom.parent(id));
                settle_joints(lua, if attachment { part.unwrap_or(id) } else { id });
            }
            if let Some(value) = with_world(lua, |w| w.styles.unstyled(w, id, p.id)) {
                return Ok((to_lua(lua, &value, p.enum_id)?, false, None));
            }
            let (value, plain) = read(lua, &c, id, p.name, Some((p.id, p.enum_id)))?;
            if plain
                && identity == Identity::Game
                && p.required_capability.is_none()
                && let Some((static_key, _)) = found
            {
                fast = Some(register_fast_read(&c, id, static_key, p));
            }
            Ok(value)
        }
        Some(Member::Method {
            owner,
            name,
            preferred,
        }) => Ok(LuaValue::Function(method_function(
            lua, owner, name, preferred,
        )?)),
        Some(Member::Event {
            name,
            capability: Some(capability),
        }) if !crate::api::methods::script_context::may_use_capability(lua) => {
            Ok(mlua::IntoLua::into_lua(
                LSignal {
                    instance: id,
                    kind: SignalKind::Locked(name, capability),
                },
                lua,
            )?)
        }
        Some(Member::Event { name, .. }) => Ok(mlua::IntoLua::into_lua(
            LSignal {
                instance: id,
                kind: SignalKind::Event(name),
            },
            lua,
        )?),
        Some(
            Member::Locked([security, _])
            | Member::Untyped {
                security: [security, _],
                ..
            },
        ) if !allowed(security, identity) => Err(ScriptError(format!(
            "The current thread cannot read '{key}' (lacking capability {})",
            security.capability()
        ))),
        Some(Member::Untyped {
            value_type: "TweenInfo",
            ..
        }) => Ok(mlua::IntoLua::into_lua(
            crate::types::tween_info::LTweenInfo::default(),
            lua,
        )?),
        Some(Member::Locked(_) | Member::Untyped { .. }) => {
            let class = with_world(lua, |w| {
                let class = w.dom.class_name(id).to_owned();
                w.count_unimplemented(format!("{class}.{key}"));
                class
            });
            if identity == Identity::Core {
                return Ok((LuaValue::Nil, false, None));
            }
            Err(ScriptError(format!(
                "{class}.{key} is not implemented in Rook yet"
            )))
        }
        Some(Member::Denied {
            verb: "access",
            security,
        }) if let Some((_, Member::Event { name, .. })) =
            find_member_in(&ctx(lua), id, key, Identity::Core) =>
        {
            Ok(mlua::IntoLua::into_lua(
                LSignal {
                    instance: id,
                    kind: SignalKind::Locked(name, security.capability()),
                },
                lua,
            )?)
        }
        Some(Member::Denied { verb, security }) => {
            let message = format!(
                "The current thread cannot {verb} '{key}' (lacking capability {})",
                security.capability()
            );
            if verb != "call" || security.capability() != "Plugin" {
                return Err(ScriptError(message));
            }
            let refused =
                lua.create_function(move |_, _: mlua::MultiValue| -> mlua::Result<()> {
                    Err(crate::types::err(message.clone()))
                })?;
            Ok(LuaValue::Function(refused))
        }
        Some(Member::Callback(_)) => {
            let class = with_world(lua, |w| w.dom.class_name(id).to_owned());
            Err(ScriptError(format!(
                "{key} is a callback member of {class}; you can only set the callback value, get is not available"
            )))
        }
        None => {
            let child = with_world(lua, |w| {
                let found = w.dom.find_first_child(id, key, false);
                internal_services::visible_match(lua, w, id, key, false, found)
            });
            match child {
                Some(child) => Ok(LuaValue::UserData(push_instance(lua, child)?)),
                // Not cached as a member: a child of this spelling on
                // another instance comes first.
                None if let Some(capitalized) = capitalized_member(lua, id, key) => {
                    get_member(lua, id, &capitalized).map(|(value, ..)| value)
                }
                // Members newer than Rook's API snapshot that Roblox's
                // CoreScripts read: nil, counted (see `calls::method_function`).
                None if crate::api::scripts::caller_is_core(lua) => {
                    with_world(lua, |w| {
                        let class = w.dom.class_name(id).to_owned();
                        w.count_unimplemented(format!("{class}.{key} (unknown)"));
                    });
                    Ok(LuaValue::Nil)
                }
                None if with_world(lua, |w| {
                    id == w.dom.root() && internal_services::reads_nil(key, w.is_client)
                }) =>
                {
                    Ok(LuaValue::Nil)
                }
                None => Err(not_a_member(lua, id, key)),
            }
        }
    }?;
    Ok((value, method, fast))
}

/// The property `key` names for the calling script, after the same
/// identity and read checks a property read makes. `None` when `key` is
/// not a property at all; a denied or write-only property is an error, so
/// style and query methods cannot read what a script may not.
pub(crate) fn readable_property(
    lua: &Lua,
    id: InstanceId,
    key: &str,
) -> ApiResult<Option<(PropertyId, &'static str)>> {
    let (member, identity) = find_member(lua, id, key, false);
    let Some(Member::Property(p)) = member else {
        return Ok(None);
    };
    check_read(lua, key, p, identity)?;
    Ok(Some((p.id, p.name)))
}

pub(crate) fn check_property_capability(
    lua: &Lua,
    key: &str,
    p: PropInfo,
    write: bool,
) -> ApiResult<()> {
    let capability = if write {
        p.write_capability.or(p.required_capability)
    } else {
        p.required_capability
    };
    let Some(capability) = capability else {
        return Ok(());
    };
    if crate::api::methods::script_context::may_use_capability(lua) {
        return Ok(());
    }
    let verb = if write { "write" } else { "read" };
    Err(ScriptError(format!(
        "The current thread cannot {verb} '{key}' (lacking capability {capability})"
    )))
}

pub(super) fn refused_capability(p: PropInfo, security: Security) -> &'static str {
    p.required_capability
        .or(p.write_capability)
        .filter(|&c| c == Capability::PluginOrOpenCloud.name())
        .unwrap_or_else(|| security.capability())
}

pub(crate) fn check_read_security(key: &str, p: PropInfo, identity: Identity) -> ApiResult<()> {
    if allowed(p.security[0], identity) {
        return Ok(());
    }
    Err(ScriptError(format!(
        "The current thread cannot read '{key}' (lacking capability {})",
        refused_capability(p, p.security[0])
    )))
}

fn check_read(lua: &Lua, key: &str, p: PropInfo, identity: Identity) -> ApiResult<()> {
    check_read_security(key, p, identity)?;
    check_property_capability(lua, key, p, false)?;
    if p.flags.write_only || p.scriptability == Scriptability::Write {
        return Err(ScriptError(format!("{key} is a write-only member")));
    }
    Ok(())
}

/// Style rules run later, outside the originating script. Never let a
/// rule use that context to write a protected or read-only property.
pub(crate) fn style_property(lua: &Lua, id: InstanceId, key: &str) -> Option<&'static str> {
    let (_, Member::Property(p)) = find_member_in(&ctx(lua), id, key, Identity::Game)? else {
        return None;
    };
    if p.flags.read_only
        || p.flags.write_only
        || p.required_capability.is_some()
        || p.write_capability.is_some()
        || matches!(p.scriptability, Scriptability::Read | Scriptability::Write)
        || p.security != [Security::None; 2]
        || matches!(p.name, "Name" | "Parent" | "Sandboxed" | "Capabilities")
    {
        return None;
    }
    Some(p.name)
}

/// The member a read of `key` reaches when `key` names neither a member
/// nor a child: the same name with its first letter capitalized
/// (`mouse.x`, `label.textSize`, `run.renderStepped`). Only the first
/// letter changes, and writes never fall back. Observed in Studio 0.747,
/// `docs/behavior/scripting/member-lookup.md`.
fn capitalized_member(lua: &Lua, id: InstanceId, key: &str) -> Option<String> {
    let mut chars = key.chars();
    let first = chars.next().filter(char::is_ascii_lowercase)?;
    let capitalized = first.to_ascii_uppercase().to_string() + chars.as_str();
    let known = find_member(lua, id, &capitalized, false).0.is_some()
        || (capitalized == "User" && with_world(lua, |w| w.dom.is_a(id, "Player")));
    known.then_some(capitalized)
}

/// Properties saying where a part is: reading one brings it to where its
/// joints hold it (`rook_physics::Physics::settle_joints`).
const PLACE_READS: [&str; 10] = [
    "CFrame",
    "Position",
    "Orientation",
    "Rotation",
    "ExtentsCFrame",
    "WorldCFrame",
    "WorldPosition",
    "WorldOrientation",
    "WorldAxis",
    "TransformedWorldCFrame",
];

/// Bring `part` to where its joints hold it.
pub(crate) fn settle_joints(lua: &Lua, part: InstanceId) {
    with_world(lua, |w| {
        if w.physics.joints_unsettled(&w.dom) {
            let w = &mut *w;
            w.physics.settle_joints(&mut w.dom, part);
        }
    });
}

/// Bring the parts of a model to where their joints hold them.
pub(crate) fn settle_joints_within(lua: &Lua, model: InstanceId) {
    with_world(lua, |w| {
        if w.physics.joints_unsettled(&w.dom) {
            let w = &mut *w;
            w.physics.settle_joints_within(&mut w.dom, model);
        }
    });
}

/// Remember that reading `key` on `id`'s class is a plain read of `p`,
/// and give `key` its member id. Derived properties (`properties::get`)
/// depend only on the class, so what holds for one instance holds for
/// every instance of its class.
pub(super) fn register_fast_read(c: &Ctx, id: InstanceId, key: &'static str, p: PropInfo) -> u32 {
    let member = {
        let mut ids = c.member_ids.borrow_mut();
        let next = ids.len() as u32;
        *ids.entry(key).or_insert(next)
    };
    if let Some(class) = c.world.borrow().dom.get(id).map(|i| i.class) {
        c.fast_reads
            .borrow_mut()
            .insert((class, member), (p.id, p.enum_id));
    }
    member
}

/// `inst.Key` by member id, for keys [`get_member`] found to be plain
/// stored properties of the instance's class. The second result is `None`
/// for a value, 1 when the value is an instance's key (the shim turns it
/// into the instance's userdata without a trip through Rust), 2 for the
/// instance's `Name` (the shim keeps it until a rename), and 0 when
/// the read must take the general path: another class, an unknown class,
/// or an instance with runtime-only values.
pub(super) fn fast_read(
    lua: &Lua,
    c: &Ctx,
    id: InstanceId,
    member: u32,
) -> mlua::Result<(LuaValue, Option<u8>)> {
    const SLOW: (LuaValue, Option<u8>) = (LuaValue::Nil, Some(0));
    let value = {
        let w = c.world.borrow();
        let Some(inst) = w.dom.get(id).filter(|i| i.unknown_class.is_none()) else {
            return Ok(SLOW);
        };
        let Some(&(pid, enum_id)) = c.fast_reads.borrow().get(&(inst.class, member)) else {
            return Ok(SLOW);
        };
        if c.runtime_prop_ids.borrow().contains(&id) {
            return Ok(SLOW);
        }
        // The general path settles joints first.
        if w.physics.joints_unsettled(&w.dom)
            && PLACE_READS.contains(&w.dom.database().property(pid).name)
        {
            return Ok(SLOW);
        }
        // The most read property: made from the instance's own name, as
        // `property` would copy it first.
        if pid == w.dom.name_property() {
            return Ok((
                LuaValue::String(lua.create_string(w.dom.name(id))?),
                Some(2),
            ));
        }
        (
            w.styles
                .unstyled(&w, id, pid)
                .or_else(|| w.dom.property(id, pid)),
            enum_id,
        )
    };
    Ok(match value {
        (Some(Value::Ref(Some(r))), _) => (key_of(InstanceId::from_ref(r)).value(), Some(1)),
        (Some(v), enum_id) => (to_lua(lua, &v, enum_id)?, None),
        (None, _) => (LuaValue::Nil, None),
    })
}
