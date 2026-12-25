use super::*;
use crate::api::methods::script_context;

/// `Instance.new(className, parent)`. Parent is set last, after the
/// instance exists (the parent argument is discouraged but supported).
pub(super) fn instance_new(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "new");
    let class_name = a.string(0)?;
    let parent = a.opt_instance(1)?;
    let db = rook_reflection::database();
    let unknown = || {
        ScriptError(format!(
            "Unable to create an Instance of type \"{class_name}\""
        ))
    };
    let class = db.class_by_name(&class_name).ok_or_else(unknown)?;
    if let Some(refused) = refusal(class.name)
        && !script_context::may_use_capability(lua)
    {
        return Err(ScriptError(refused));
    }
    if (class.flags.not_creatable || class.flags.service) && !created_anyway(class.name) {
        return Err(unknown());
    }
    if let Some(p) = parent {
        if matches!(class.name, "WrapLayer" | "WrapTarget" | "WrapDeformer")
            && with_world(lua, |w| crate::api::properties::refuses_wrap(&w.dom, p))
        {
            return Err(ScriptError(crate::api::properties::WRAP_PARENT.into()));
        }
        if class.name == "CustomLog" {
            return Err(ScriptError("CustomLog instances cannot be parented".into()));
        }
        if with_world(lua, |w| w.dom.is_a(p, "CustomLog")) {
            return Err(ScriptError(
                "CustomLog instances cannot contain other instances".into(),
            ));
        }
    }
    let id = with_world(lua, |w| {
        let id = w.dom.create(class.id);
        if w.is_client && class.name == "Humanoid" {
            w.looks.client_humanoids.insert(id);
        }
        if let Some(name) = new_name(class.name) {
            // A new instance has no parent, so renaming it can't fail.
            let _ = w.dom.set_name(id, name.to_owned());
        }
        id
    });
    if let Some(p) = parent {
        crate::api::methods::mutate(lua, |w| w.dom.set_parent(id, Some(p)))?;
    }
    Outcome::ret(lua, push_instance(lua, id)?)
}

fn created_anyway(class: &str) -> bool {
    matches!(
        class,
        "HeightmapImporterService"
            | "MemoryStoreService"
            | "ProximityPromptService"
            | "TestService"
            | "VirtualInputManager"
    )
}

pub(crate) fn refusal(class: &str) -> Option<String> {
    let capability = match class {
        "PluginAction" | "PluginCapabilities" | "StandalonePluginScripts" => "Plugin",
        "DebuggerWatch" => "LocalUser",
        "Player" => "WritePlayer",
        "CustomLog" | "RealtimeMedia" => "InternalTest",
        "CSGDictionaryService" | "FlyweightService" | "NonReplicatedCSGDictionaryService" => {
            "RobloxEngine"
        }
        "AvatarAbilityRules"
        | "Breakpoint"
        | "ExplorerFilter"
        | "Noise"
        | "RTAnimationTracker"
        | "RelativeGui"
        | "StateMachineDefinition"
        | "StudioAttachment"
        | "StudioCallout"
        | "TrackerStreamAnimation"
        | "VideoDeviceInput" => "RobloxScript",
        "AuroraScript" => return Some("This type can not be instantiated".into()),
        "InternalSyncItem" => {
            return Some("Internal Permission is required for this feature.".into());
        }
        "ParabolaAdornment" => {
            return Some(format!(
                "{class} may only be instantiated by CoreScripts at this time"
            ));
        }
        _ => return None,
    };
    Some(format!(
        "The current thread cannot create '{class}' (lacking capability {capability})"
    ))
}

pub(super) fn instance_table(lua: &Lua) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("new", api_fn(lua, instance_new)?)?;
    Ok(t)
}
