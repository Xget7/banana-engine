use super::*;
use crate::api::sandbox;

/// Read a property by canonical name, including derived ones.
pub(crate) fn read_property(lua: &Lua, id: InstanceId, name: &str) -> ApiResult<LuaValue> {
    let prop = with_world(lua, |w| {
        let class = w.dom.get(id)?.class;
        let p = w.dom.database().find_canonical_property(class, name)?;
        let enum_id = match p.ty {
            PropertyType::Enum(e) => Some(e),
            PropertyType::Value(_) => None,
        };
        Some((p.id, enum_id))
    });
    Ok(read(lua, &ctx(lua), id, name, prop)?.0)
}

/// Read a property given its canonical name and, when the database has
/// it, its ID and enum. Also says whether this was a plain read of the
/// stored value (not a derived property or a view of another).
pub(super) fn read(
    lua: &Lua,
    c: &Ctx,
    id: InstanceId,
    name: &str,
    prop: Option<(PropertyId, Option<EnumId>)>,
) -> ApiResult<(LuaValue, bool)> {
    let inactive =
        (crate::runtime::area::current().read_refusal)(&c.world.borrow(), id, prop.map(|p| p.0));
    if let Some(e) = inactive {
        return Err(ScriptError(e.into()));
    }
    if let Some(value) = crate::api::methods::physics::sensors::on_read(lua, id, name)? {
        let lua_value = to_lua(lua, &value, prop.and_then(|(_, e)| e))?;
        return Ok((lua_value, false));
    }
    let laid_out = rook_gui::is_layout_output(name);
    if laid_out {
        crate::api::methods::gui::layouts::refresh(lua, None, false);
        let start = {
            let mut w = c.world.borrow_mut();
            let w = &mut *w;
            let start = w.dom.journal().end();
            w.gui.sync_for(&mut w.dom, id);
            start
        };
        // What moved fires Changed, as a layout in the frame does.
        dispatch(lua, start);
    }
    if name == "RunService"
        && c.world.borrow().dom.root() == id
        && let Some(service) = c.world.borrow().dom.find_service("RunService")
    {
        let value = to_lua(lua, &Value::Ref(Some(service.to_ref())), None)?;
        return Ok((value, false));
    }
    let (value, plain) = {
        let w = c.world.borrow();
        match prop.and(properties::content_target(&w, id, name)) {
            Some(target) => (
                w.dom.property(id, target).map(|v| {
                    Value::ContentId(v.content_url().unwrap_or_default().to_owned().into())
                }),
                false,
            ),
            None => match properties::get(&w, id, name) {
                Some(v) => (Some(v), false),
                None => (
                    prop.and_then(|(pid, _)| w.dom.property(id, pid)),
                    prop.is_some()
                        && !laid_out
                        && !(crate::runtime::area::current().keeps_read)(&w.dom, id),
                ),
            },
        }
    };
    let value = match value {
        Some(v) => to_lua(lua, &v, prop.and_then(|(_, e)| e))?,
        None => LuaValue::Nil,
    };
    Ok((value, plain))
}

/// Whether a remote in the DataModel is on the other side than the one
/// asked for. Studio lets a script handle either side of one outside it.
pub(crate) fn on_other_side(lua: &Lua, remote: InstanceId, client: bool) -> bool {
    with_world(lua, |w| {
        w.is_client != client && w.dom.is_ancestor_of(w.dom.root(), remote)
    })
}

pub(crate) fn set_member(lua: &Lua, id: InstanceId, key: &str, value: LuaValue) -> ApiResult<()> {
    // Member added after the pinned 0.744 reflection snapshot.
    if key == "ServerRegion" && with_world(lua, |w| w.dom.is_a(id, "DataModel")) {
        return Err(ScriptError(
            "Unable to assign property ServerRegion. Property is read only".into(),
        ));
    }
    if key == "User" && with_world(lua, |w| w.dom.is_a(id, "Player")) {
        return Err(ScriptError(format!(
            "The current thread cannot write 'User' (lacking capability {})",
            property_security("Player", "User")[1].capability()
        )));
    }
    let (member, identity) = find_member(lua, id, key, true);
    let p = match member {
        Some(Member::Property(p)) => p,
        Some(Member::Callback(name)) => {
            sandbox::check_write(lua, name)?;
            let side = match name {
                "OnClientInvoke" => Some("client"),
                "OnServerInvoke" => Some("server"),
                _ => None,
            };
            if let Some(side) = side
                && on_other_side(lua, id, side == "client")
            {
                return Err(ScriptError(format!(
                    "{name} can only be implemented on the {side}"
                )));
            }
            if let Some(refusal) = with_world(lua, |w| properties::bounds::wrong_side(w, id, name))
            {
                return Err(ScriptError(refusal.into()));
            }
            if name == "OnClose"
                && !value.is_nil()
                && methods::instances::bindables::get_callback(lua, id, name)?.is_some()
            {
                return Err(ScriptError("OnClose is already set".into()));
            }
            let f = match value {
                LuaValue::Function(f) => Some(f),
                _ => None,
            };
            methods::instances::bindables::set_callback(lua, id, name, f)?;
            return Ok(());
        }
        Some(
            Member::Locked([_, security])
            | Member::Untyped {
                security: [_, security],
                ..
            },
        ) if !allowed(security, identity) => {
            return Err(ScriptError(format!(
                "The current thread cannot write '{key}' (lacking capability {})",
                security.capability()
            )));
        }
        Some(Member::Untyped {
            value_type,
            read_only,
            ..
        }) => {
            let given = crate::runtime::ctx::args::type_name(&value);
            if given != value_type {
                return Err(ScriptError(format!(
                    "Unable to assign property {key}. {value_type} expected, got {given}"
                )));
            }
            if read_only {
                return Err(ScriptError(format!(
                    "Unable to assign property {key}. Property is read only"
                )));
            }
            set_runtime_property(lua, id, key, value)?;
            return Ok(());
        }
        // Roblox's CoreScripts set members newer than Rook's API snapshot
        // (`ScreenGui.OnTopOfCoreBlur`): ignored, counted.
        None if crate::api::scripts::caller_is_core(lua) => {
            with_world(lua, |w| {
                let class = w.dom.class_name(id).to_owned();
                w.count_unimplemented(format!("{class}.{key} (unknown)"));
            });
            return Ok(());
        }
        _ => return Err(not_a_member(lua, id, key)),
    };
    if let Some(refused) = refused_write(lua, id, p.name) {
        if p.name != "MaxItems" && super::lookup::get_member(lua, id, key)?.0 == value {
            return Ok(());
        }
        if p.name == "DisplayName" {
            convert(lua, id, p.name, key, &value).map_err(|e| e.under(key))?;
        }
        return Err(ScriptError(refused));
    }
    check_access(lua, key, p, identity)?;
    if p.read_only() {
        if p.name == "MaxExtents" && with_world(lua, |w| w.dom.is_a(id, "Terrain")) {
            return Err(ScriptError(format!(
                "Unable to set property {key}, type Region3int16"
            )));
        }
        if let Err(refused) = convert(lua, id, p.name, key, &value) {
            return Err(refused.under(key));
        }
        return Err(read_only(key));
    }
    write(lua, id, p.name, key, &value, true)
        .map_err(|e| ScriptError(format!("Unable to assign property {key}. {e}")))
        .and_then(|r| r)?;
    Ok(())
}

fn refused_write(lua: &Lua, id: InstanceId, property: &str) -> Option<String> {
    let (player, debris, is_client) = with_world(lua, |w| {
        (
            w.dom.is_a(id, "Player"),
            w.dom.is_a(id, "Debris"),
            w.is_client,
        )
    });
    let what = match property {
        "UserId" | "userId" if player => "Player's ID",
        "DisplayName" if player => "Player's display name",
        "HasVerifiedBadge" if player => "Player's Verified Badge Status",
        "MaxItems" if debris => "DebrisService MaxItems is restricted",
        _ => return None,
    };
    if methods::script_context::may_use_capability(lua) {
        return None;
    }
    Some(if debris {
        format!("The current thread cannot access '{what}' (lacking capability LocalUser)")
    } else if is_client && property == "HasVerifiedBadge" {
        "setHasVerifiedBadge can only be called by the backend server".into()
    } else {
        format!("The current thread cannot set '{what}' (lacking capability WritePlayer)")
    })
}

pub(crate) fn reset_target(
    lua: &Lua,
    id: InstanceId,
    key: &str,
) -> ApiResult<(&'static str, PropertyId)> {
    let (member, identity) = find_member(lua, id, key, true);
    let Some(Member::Property(p)) = member else {
        return Err(ScriptError(format!("{key} is not a valid property name.")));
    };
    check_access(lua, key, p, identity)?;
    sandbox::check_write(lua, p.name)?;
    if p.read_only() {
        return Err(read_only(key));
    }
    let stored = with_world(lua, |w| {
        properties::stored_property(w, id, p.name).unwrap_or(p.id)
    });
    Ok((p.name, stored))
}

pub(crate) fn describe_property(lua: &Lua, id: InstanceId, key: &str) -> Option<(String, bool)> {
    let (Some(Member::Property(p)), _) = find_member(lua, id, key, true) else {
        return None;
    };
    let class = with_world(lua, |w| w.dom.get(id).map(|i| i.class))?;
    let declared = database().find_property(class, key)?;
    Some((
        methods::reflection::property_type_name(declared),
        p.read_only() || sandbox::check_write(lua, p.name).is_err(),
    ))
}

fn check_access(lua: &Lua, key: &str, p: PropInfo, identity: Identity) -> ApiResult<()> {
    // What can't be read names the read's capability, whatever writing takes
    // (conformance case `instance/locked_member_children`).
    if let Some(denied) = p.security.into_iter().find(|&s| !allowed(s, identity)) {
        return Err(ScriptError(format!(
            "The current thread cannot write '{key}' (lacking capability {})",
            super::lookup::refused_capability(p, denied)
        )));
    }
    check_property_capability(lua, key, p, true)
}

fn read_only(key: &str) -> ScriptError {
    ScriptError(format!(
        "Unable to assign property {key}. Property is read only"
    ))
}

enum Refused {
    Type(String),
    Value(String),
}

impl Refused {
    fn under(self, key: &str) -> ScriptError {
        ScriptError(match self {
            Self::Type(e) => format!("Unable to assign property {key}. {e}"),
            Self::Value(e) => e,
        })
    }
}

const PARENT_REFUSED_BY_TYPE: [&str; 11] = [
    "BadgeService",
    "DataStoreService",
    "HttpService",
    "Lighting",
    "MarketplaceService",
    "MessagingService",
    "ReplicatedStorage",
    "ServerScriptService",
    "ServerStorage",
    "SoundService",
    "Teams",
];

fn parent_refusal(lua: &Lua, id: InstanceId, error: rook_dom::DomError) -> ScriptError {
    if matches!(error, rook_dom::DomError::ParentLocked { .. }) {
        let class = with_world(lua, |w| w.dom.class_name(id).to_owned());
        if PARENT_REFUSED_BY_TYPE.contains(&class.as_str()) {
            return ScriptError(format!("Cannot change Parent of type {class}"));
        }
    }
    error.into()
}

fn replaced_camera(lua: &Lua, id: InstanceId, name: &str, to: &Value) -> Option<InstanceId> {
    let Value::Ref(Some(to)) = to else {
        return None;
    };
    if name != "CurrentCamera" {
        return None;
    }
    with_world(lua, |w| {
        w.dom
            .ref_property(id, name)
            .filter(|&old| w.dom.is_a(id, "Workspace") && old != InstanceId::from_ref(*to))
    })
}

fn convert(
    lua: &Lua,
    id: InstanceId,
    name: &str,
    written: &str,
    value: &LuaValue,
) -> Result<rook_types::Value, Refused> {
    let Some(ty) = with_world(lua, |w| {
        let class = w.dom.get(id)?.class;
        Some(database().find_canonical_property(class, name)?.ty)
    }) else {
        return Err(Refused::Type(format!("{name} is not a property")));
    };
    let referent = with_world(lua, |w| properties::referent_class(w, id, name));
    let lenient = name == "StartDistance" && with_world(lua, |w| w.dom.is_a(id, "Atmosphere"));
    let converted = from_lua(lua, value, ty).or_else(|e| {
        if lenient {
            Ok(rook_types::Value::Float32(0.0))
        } else {
            Err(e)
        }
    });
    let converted = converted.map_err(|e| {
        Refused::Type(match referent {
            Some(class) => e.replacen("Instance expected", &format!("{class} expected"), 1),
            None => e,
        })
    })?;
    match with_world(lua, |w| {
        properties::rejected(w, id, name, written, &converted)
    }) {
        Some(e) => Err(Refused::Value(e)),
        None => Ok(converted),
    }
}

/// Convert and store a property, then fire its signals. The outer error is
/// a conversion failure (gets the "Unable to assign" prefix); the inner one
/// comes from the DOM (locked parent, cycles) and is reported as is.
pub(crate) fn write_property(
    lua: &Lua,
    id: InstanceId,
    name: &str,
    value: &LuaValue,
) -> Result<ApiResult<()>, String> {
    write(lua, id, name, name, value, false)
}

fn write(
    lua: &Lua,
    id: InstanceId,
    name: &str,
    written: &str,
    value: &LuaValue,
    script: bool,
) -> Result<ApiResult<()>, String> {
    let db = database();
    let (class, start) = with_world(lua, |w| {
        (w.dom.get(id).map(|i| i.class), w.dom.journal().end())
    });
    let Some(class) = class else {
        return Ok(Err(ScriptError("instance no longer exists".into())));
    };
    let prop = db
        .find_canonical_property(class, name)
        .ok_or_else(|| format!("{name} is not a property"))?;
    let converted = match convert(lua, id, name, written, value) {
        Ok(converted) => converted,
        Err(Refused::Type(e)) if name == "Parent" => {
            return Ok(Err(ScriptError(format!("invalid argument #3 ({e})"))));
        }
        Err(Refused::Type(e)) => return Err(e),
        Err(Refused::Value(e)) => return Ok(Err(ScriptError(e))),
    };
    if let Err(e) = sandbox::check_write(lua, name) {
        return Ok(Err(e));
    }
    let loadstring_setting =
        name == "LoadStringEnabled" && with_world(lua, |w| w.dom.is_a(id, "ServerScriptService"));
    let mut converted = if script {
        let named = matches!(converted, Value::Ref(Some(_)));
        let kept = match with_world(lua, |w| {
            properties::bounds::kept(w, id, name, value, converted)
        }) {
            Ok(Some(kept)) => kept,
            Ok(None) => return Ok(Ok(())),
            Err(e) => return Ok(Err(ScriptError(e))),
        };
        if name == "Source" {
            let refused = named && matches!(kept, Value::Ref(None));
            with_world(lua, |w| {
                if w.dom.is_a(id, "CustomEventReceiver") {
                    w.custom_events.writing_source(id, refused);
                }
            });
        }
        kept
    } else {
        converted
    };
    let rescale = script
        .then(|| {
            (crate::runtime::area::current().before_scale_write)(lua, id, name, &mut converted)
        })
        .flatten();
    if name == "Parent" {
        let rook_types::Value::Ref(r) = converted else {
            return Ok(Ok(()));
        };
        let parent = r.map(InstanceId::from_ref);
        let result = crate::runtime::removal::set_parent(lua, id, parent);
        if result.is_ok()
            && let Err(e) = with_world(lua, |w| {
                crate::api::methods::audio::sound::show_built_in(w, id)
            })
        {
            return Ok(Err(ScriptError::from(e)));
        }
        if let (Some(rescale), Ok(())) = (rescale, &result)
            && let Err(e) = (crate::runtime::area::current().after_scale_write)(lua, &*rescale)
        {
            return Ok(Err(e));
        }
        return Ok(result.map_err(|e| parent_refusal(lua, id, e)));
    }
    let replaced_camera = replaced_camera(lua, id, name, &converted);
    let selection = properties::selection::before(lua, id, name, &converted);
    let sound_before = matches!(name, "SoundId" | "AudioContent" | "Asset" | "AssetId")
        .then(|| with_world(lua, |w| w.dom.content_property(id, "AudioContent")));
    let sensor_before = crate::api::methods::physics::sensors::before_write(lua, id, name);
    let jump_request = (crate::runtime::area::current().jump_request)(lua, id, name, &converted);
    let result = with_world(lua, |w| {
        properties::copy_icon(w, id, name, &converted)?;
        // Older names some content properties keep are plain strings
        // (`AudioPlayer.AssetId`).
        let url = match &converted {
            Value::String(s) => Some(s.as_str()),
            v => v.content_url(),
        };
        if let (Some(target), Some(url)) = (properties::content_target(w, id, name), url) {
            // A Decal's or Texture's image set to a web URL is stored as its
            // asset id (`rook_content::image_url_rewrite`).
            let rewritten = (matches!(name, "Texture" | "ColorMap") && w.dom.is_a(id, "Decal"))
                .then(|| rook_content::image_url_rewrite(url))
                .flatten();
            let url = rewritten.as_deref().unwrap_or(url);
            // A SpecialMesh given a mesh or a texture becomes a FileMesh
            // (observed in Studio 0.742; conformance case `content/decal`).
            if matches!(name, "MeshId" | "TextureId")
                && !url.is_empty()
                && w.dom.class_name(id) == "SpecialMesh"
            {
                w.dom.set_property_by_name(
                    id,
                    "MeshType",
                    rook_types::MeshType::FileMesh.into(),
                )?;
            }
            return w
                .dom
                .set_property(id, target, properties::content_value(url));
        }
        if let Some(r) = properties::set(w, id, name, &converted) {
            return r.and_then(|()| match name.starts_with("Grip") {
                true => (crate::runtime::area::current().grip_written)(w, id),
                false => Ok(()),
            });
        }
        match name {
            "Name" => {
                let rook_types::Value::String(s) = converted else {
                    return Ok(());
                };
                w.dom.set_name(id, s)
            }
            "Grip" => {
                w.dom.set_property(id, prop.id, converted)?;
                (crate::runtime::area::current().grip_written)(w, id)
            }
            _ => w.dom.set_property(id, prop.id, converted),
        }
    });
    let mut loaded = None;
    let result = result.and_then(|()| {
        if let Some(before) = sound_before {
            loaded = with_world(lua, |w| {
                crate::api::methods::audio::sound::show_file(w, id, before.as_deref())
            })?;
        }
        Ok(())
    });
    if loadstring_setting && result.is_ok() {
        let enabled = with_world(lua, |w| {
            !w.is_client
                && w.dom
                    .bool_property(id, "LoadStringEnabled")
                    .unwrap_or(false)
        });
        crate::api::globals::set_loadstring(lua, enabled).map_err(|e| e.to_string())?;
    }
    let mut unrecorded = None;
    if script && result.is_ok() {
        // Immediate handlers must see the new override, even when the
        // assigned value is identical to the current styled value.
        unrecorded = with_world(lua, |w| {
            let pid = properties::stored_property(w, id, name).unwrap_or(prop.id);
            let styled = w.styles.script_wrote(id, pid);
            (styled && w.dom.journal().end() == start).then_some(pid)
        });
    }
    dispatch(lua, start);
    if let Some(url) = loaded {
        crate::api::methods::audio::sound::fire_loaded(lua, id, &url).map_err(|e| e.to_string())?;
    }
    if let Some(property) = unrecorded {
        crate::runtime::threads::fire_change(lua, id, property);
    }
    if script && let Some(before) = sensor_before {
        crate::api::methods::physics::sensors::on_write(lua, id, name, &before);
    }
    if let (Some(selection), Ok(())) = (selection, &result) {
        selection.after(lua);
    }
    if let (Some(service), Ok(())) = (jump_request, &result) {
        crate::runtime::threads::fire(
            lua,
            &crate::runtime::signal::SignalKey::event(service, "JumpRequest"),
            &[],
        );
    }
    if let (Some(rescale), Ok(())) = (rescale, &result)
        && let Err(e) = (crate::runtime::area::current().after_scale_write)(lua, &*rescale)
    {
        return Ok(Err(e));
    }
    if let Some(old) = replaced_camera
        && result.is_ok()
        && let Err(e) = crate::runtime::removal::set_parent(lua, old, None)
    {
        return Ok(Err(ScriptError::from(e)));
    }
    Ok(result.map_err(ScriptError::from))
}
