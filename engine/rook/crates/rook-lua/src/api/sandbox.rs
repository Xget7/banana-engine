use mlua::{Function, Lua, Table, Thread, UserData, UserDataRef, Value as LuaValue};
use rook_dom::InstanceId;

use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, with_world};

const ENVIRONMENTS: &str = "rook.script_grants";
const THREADS: &str = "rook.thread_grants";

struct Grant(u64);

impl UserData for Grant {}

#[derive(Clone, Copy)]
enum Identity {
    Ordinary,
    Sandboxed(u64),
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    for key in [ENVIRONMENTS, THREADS] {
        let table = lua.create_table()?;
        let mt = lua.create_table()?;
        mt.raw_set("__mode", "k")?;
        table.set_metatable(Some(mt))?;
        lua.set_named_registry_value(key, table)?;
    }
    Ok(())
}

fn stored(lua: &Lua, identity: Identity) -> mlua::Result<LuaValue> {
    Ok(match identity {
        Identity::Ordinary => LuaValue::Boolean(false),
        Identity::Sandboxed(bits) => LuaValue::UserData(lua.create_userdata(Grant(bits))?),
    })
}

fn read(value: LuaValue) -> Option<Identity> {
    match value {
        LuaValue::Boolean(_) => Some(Identity::Ordinary),
        LuaValue::UserData(u) => {
            let grant: UserDataRef<Grant> = u.borrow().ok()?;
            Some(Identity::Sandboxed(grant.0))
        }
        _ => None,
    }
}

fn record(lua: &Lua, env: &Table, identity: Identity) -> mlua::Result<()> {
    lua.named_registry_value::<Table>(ENVIRONMENTS)?
        .raw_set(env.clone(), stored(lua, identity)?)
}

pub(crate) fn ordinary(lua: &Lua, env: &Table) -> mlua::Result<()> {
    record(lua, env, Identity::Ordinary)
}

pub(crate) fn script(lua: &Lua, env: &Table, id: InstanceId) -> mlua::Result<()> {
    let grant = with_world(lua, |w| {
        let grant = w.dom.sandbox_grant(id);
        w.any_sandboxed |= grant.is_some();
        grant
    });
    record(
        lua,
        env,
        grant.map_or(Identity::Ordinary, Identity::Sandboxed),
    )
}

fn frame_environment(lua: &Lua) -> Option<(Table, Identity)> {
    let environments = lua.named_registry_value::<Table>(ENVIRONMENTS).ok()?;
    for level in 0.. {
        let env = lua.inspect_stack(level, |d| d.function().environment())?;
        if let Some(env) = env
            && let Some(identity) = environments
                .raw_get::<LuaValue>(env.clone())
                .ok()
                .and_then(read)
        {
            return Some((env, identity));
        }
    }
    None
}

fn identity(lua: &Lua) -> Option<Identity> {
    if let Some((_, identity)) = frame_environment(lua) {
        return Some(identity);
    }
    lua.named_registry_value::<Table>(THREADS)
        .and_then(|t| t.raw_get::<LuaValue>(lua.current_thread()))
        .ok()
        .and_then(read)
}

fn any(lua: &Lua) -> bool {
    with_world(lua, |w| w.any_sandboxed)
}

fn grant(lua: &Lua) -> Option<u64> {
    if !any(lua) {
        return None;
    }
    match identity(lua) {
        Some(Identity::Ordinary) => None,
        Some(Identity::Sandboxed(bits)) => Some(bits),
        None => Some(0),
    }
}

pub(crate) fn inherit(lua: &Lua, thread: &Thread) -> mlua::Result<()> {
    if any(lua)
        && let Some(identity) = identity(lua)
    {
        lua.named_registry_value::<Table>(THREADS)?
            .raw_set(thread.clone(), stored(lua, identity)?)?;
    }
    Ok(())
}

pub(crate) fn adopt(lua: &Lua, chunk: &Function) -> mlua::Result<()> {
    let Some(bits) = grant(lua) else {
        return Ok(());
    };
    let env = match frame_environment(lua) {
        Some((env, _)) => env,
        None => {
            let env = crate::api::scripts::fresh_environment(lua)?;
            record(lua, &env, Identity::Sandboxed(bits))?;
            env
        }
    };
    chunk.set_environment(env)?;
    Ok(())
}

fn lacks(lua: &Lua, capability: &str) -> bool {
    grant(lua).is_some_and(|held| held & crate::types::capabilities::bit_of(capability) == 0)
}

fn refusal(verb: &str, name: &str, capability: &str) -> ScriptError {
    ScriptError(format!(
        "The current thread cannot {verb} '{name}' (lacking capability {capability})"
    ))
}

pub(crate) fn check_call(lua: &Lua, name: &str, capability: Option<&str>) -> ApiResult<()> {
    match capability {
        Some(capability) if lacks(lua, capability) => Err(refusal("call", name, capability)),
        _ => Ok(()),
    }
}

pub(crate) fn check_write(lua: &Lua, name: &str) -> ApiResult<()> {
    let capability = match name {
        "Sandboxed" | "Capabilities" => "CapabilityControl",
        "ProcessReceipt" => "Monetization",
        _ => return Ok(()),
    };
    if lacks(lua, capability) {
        return Err(refusal("write", name, capability));
    }
    Ok(())
}

pub(crate) fn environment_refusal(lua: &Lua, name: &str) -> Option<String> {
    grant(lua).map(|_| {
        format!(
            "The current thread cannot call '{name}' - the target uses APIs not available in the current sandbox"
        )
    })
}

pub(crate) fn guarded(
    lua: &Lua,
    name: &'static str,
    capability: &'static str,
    inner: Function,
) -> mlua::Result<Function> {
    api_fn(lua, move |lua, args| {
        check_call(lua, name, Some(capability))?;
        Ok(Outcome::Call(inner.clone(), args))
    })
}

pub(crate) fn method_capability(owner: &str, name: &str) -> Option<&'static str> {
    let mut chars = name.chars();
    let first = chars.next()?;
    let capitalized = first.to_ascii_uppercase().to_string() + chars.as_str();
    let name = capitalized.as_str();
    Some(match owner {
        "HttpService" => match name {
            "GetAsync"
            | "PostAsync"
            | "RequestAsync"
            | "GetSecret"
            | "CreateWebStreamClient"
            | "CreateWebStreamClientInternal"
            | "RequestInternal"
            | "RequestAccessTokenScopesAsync" => "Network",
            _ => return None,
        },
        "HttpRbxApiService" => match name {
            "GetAsync"
            | "GetAsyncFullUrl"
            | "PostAsync"
            | "PostAsyncFullUrl"
            | "RequestAsync"
            | "RequestLimitedAsync" => "Network",
            _ => return None,
        },
        "OpenCloudService" => match name {
            "HttpRequestAsync" | "InvokeAsync" => "Network",
            _ => return None,
        },
        "DataModel" => match name {
            "HttpGetAsync" | "HttpPostAsync" => "Network",
            "GetObjects"
            | "GetObjectsAsync"
            | "GetObjectsAllOrNone"
            | "GetObjectsList"
            | "InsertObjectsAndJoinIfLegacyAsync" => "LoadUnownedAsset",
            _ => return None,
        },
        "DataStoreService" => match name {
            "GetDataStore"
            | "GetGlobalDataStore"
            | "GetOrderedDataStore"
            | "ListDataStoresAsync" => "DataStore",
            _ => return None,
        },
        "GlobalDataStore"
        | "DataStore"
        | "OrderedDataStore"
        | "MemoryStoreQueue"
        | "MemoryStoreSortedMap"
        | "MemoryStoreHashMap" => "DataStore",
        "MemoryStoreService" => match name {
            "GetDistributedCounter" | "GetHashMap" | "GetQueue" | "GetSortedMap" => "DataStore",
            _ => return None,
        },
        "Player" => match name {
            "Kick" => "Consequences",
            "SaveData" | "LoadData" | "SaveBoolean" | "SaveInstance" | "SaveNumber"
            | "SaveString" | "LoadBoolean" | "LoadInstance" | "LoadNumber" | "LoadString" => {
                "DataStore"
            }
            _ => return None,
        },
        "Players" => match name {
            "BanAsync" | "UnbanAsync" => "Consequences",
            _ => return None,
        },
        "MessagingService" => match name {
            "PublishAsync" | "SubscribeAsync" => "ServerCommunication",
            _ => return None,
        },
        "TeleportService" => {
            if name.starts_with("Teleport") || name.starts_with("ReserveServer") {
                "Teleport"
            } else {
                return None;
            }
        }
        "MarketplaceService" => match name {
            "PromptThirdPartyPurchase" => "PromptExternalPurchase",
            "BindReceiptHandler" | "PrepareCollectiblesPurchase" | "RedeemGamePassFreeTrial" => {
                "Monetization"
            }
            _ if name.starts_with("Prompt") || name.starts_with("Perform") => "Monetization",
            _ => return None,
        },
        "CommerceService" => match name {
            "PromptCommerceProductPurchase"
            | "PromptRealWorldCommerceBrowser"
            | "PrepareCommerceProductPurchase" => "PromptExternalPurchase",
            _ => return None,
        },
        "AvatarCreationService" => match name {
            "PromptCreateAvatarAssetAsync"
            | "PromptCreateAvatarAsync"
            | "PromptCreateMakeupAsync" => "Monetization",
            _ => return None,
        },
        "InsertService" => match name {
            "LoadAsset"
            | "LoadAssetVersion"
            | "LoadAssetWithBytecodeAsync"
            | "LoadAssetWithFormat"
            | "LoadPackageAssetAsync"
            | "LoadLocalAsset" => "LoadUnownedAsset",
            _ => return None,
        },
        "AssetService" => match name {
            "LoadAssetAsync" => "LoadUnownedAsset",
            _ => return None,
        },
        _ => return None,
    })
}
