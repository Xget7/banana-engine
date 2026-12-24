use crate::api::methods::live_instance;
use mlua::{Function, Lua, MultiValue, Value as LuaValue};
use rook_content::ContentRef;
use rook_dom::{InstanceId, OPAQUE_CONTENT_PREFIX, OpaqueContent};
use rook_types::Content;

use crate::api::methods::physics::mesh_part;
use crate::api::methods::{RawMethod, mutate, ret_instance};
use crate::runtime::ctx::args::{Args, borrow_clone, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, with_world};
use crate::types::LContent;
use crate::types::content::object_id;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "InsertService" {
        return None;
    }
    Some(match name {
        "ApproveAssetId" | "ApproveAssetVersionId" => approve,
        "CreateMeshPartAsync" => create_mesh_part_async,
        "GetBaseCategories" => get_base_categories,
        "GetBaseSets" => get_base_sets,
        "GetCollection" => get_collection,
        "GetFreeDecals" => get_free_decals,
        "GetFreeDecalsAsync" => get_free_decals_async,
        "GetFreeModels" => get_free_models,
        "GetFreeModelsAsync" => get_free_models_async,
        "GetLatestAssetVersionAsync" => get_latest_asset_version_async,
        "GetUserCategories" => get_user_categories,
        "GetUserSets" => get_user_sets,
        "Insert" => insert,
        "LoadAssetVersion" => load_asset_version,
        _ => return None,
    })
}

fn asset_id(n: f64) -> i64 {
    n.round() as i64
}

fn offline(name: &str) -> ScriptError {
    ScriptError(format!(
        "InsertService:{name} requires Roblox web services and is not available offline"
    ))
}

fn int64_arg(a: &Args, i: usize) -> ApiResult<i64> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        v => number_of(v)
            .map(asset_id)
            .ok_or_else(|| a.cast_error(i, "int64")),
    }
}

fn approve(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !matches!(a.get(0), LuaValue::Boolean(_)) {
        int64_arg(a, 0)?;
    }
    Outcome::ret(lua, ())
}

fn insert(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let instance = a.instance(0)?;
    let workspace = with_world(lua, |w| w.dom.find_service("Workspace"))
        .ok_or_else(|| ScriptError("Workspace is not available".into()))?;
    mutate(lua, |w| w.dom.set_parent(instance, Some(workspace)))?;
    Outcome::ret(lua, ())
}

fn mesh_id_arg(a: &Args, i: usize) -> ApiResult<LContent> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        LuaValue::String(s) => Ok(LContent(Content::from_uri(s.to_string_lossy()))),
        LuaValue::UserData(u) => {
            borrow_clone::<LContent>(u).ok_or_else(|| a.cast_error(i, "Content"))
        }
        _ => Err(a.cast_error(i, "ContentId")),
    }
}

fn opaque_id(uri: &str) -> Option<u64> {
    uri.strip_prefix(OPAQUE_CONTENT_PREFIX)?.parse().ok()
}

fn validate_mesh(lua: &Lua, content: &LContent) -> ApiResult<()> {
    if let Some(uri) = content.0.as_uri() {
        if let Some(id) = opaque_id(uri) {
            return with_world(lua, |w| match w.dom.opaque_content(id) {
                Some(OpaqueContent::Mesh(_)) => Ok(()),
                Some(OpaqueContent::Image(_)) => Err(ScriptError(
                    "Mesh content must reference an EditableMesh".into(),
                )),
                None => Err(ScriptError(
                    "Opaque content is not held by this DataModel".into(),
                )),
            });
        }
        if uri.is_empty() {
            return Err(ScriptError("Mesh content must not be empty".into()));
        }
        if ContentRef::parse(uri).is_none() {
            return Err(ScriptError(format!(
                "Mesh content \"{uri}\" is not a valid content id"
            )));
        }
        return Ok(());
    }
    if let Some(reference) = content.0.as_object() {
        let id = object_id(&reference)
            .ok_or_else(|| ScriptError("Mesh content must reference an EditableMesh".into()))?;
        if !live_instance(lua, id, "EditableMesh") {
            return Err(ScriptError(
                "Mesh content must reference an EditableMesh".into(),
            ));
        }
        return Ok(());
    }
    Err(ScriptError("Mesh content must not be empty".into()))
}

fn create_mesh_part_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let content = mesh_id_arg(a, 0)?;
    let collision = a.enum_value(lua, 1, "CollisionFidelity")?;
    let render = a.enum_value(lua, 2, "RenderFidelity")?;
    validate_mesh(lua, &content)?;
    let fidelities = mesh_part::Fidelities {
        collision,
        render,
        fluid: None,
    };
    let id = mutate(lua, |w| mesh_part::create(w, content.0, &fidelities))?;
    ret_instance(lua, Some(id))
}

fn wait_asset_version(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "LoadAssetVersion");
    let version = asset_id(a.number(0)?);
    let thread = lua.current_thread();
    with_world(lua, |w| w.assets.queue_version(version, thread));
    Ok(Outcome::Yield)
}

fn version_helper(lua: &Lua) -> ApiResult<Function> {
    if let Some(helper) = lua.named_registry_value::<Option<Function>>("rook.load_asset_version")? {
        return Ok(helper);
    }
    let wait = api_fn(lua, wait_asset_version)?;
    let helper: Function = lua
        .load(
            "local wait = ...\nreturn function(id) local model, err = wait(id) if not model then error(err, 0) end return model end",
        )
        .set_name("=[rook] insert service")
        .call(wait)?;
    lua.set_named_registry_value("rook.load_asset_version", helper.clone())?;
    Ok(helper)
}

fn load_asset_version(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = int64_arg(a, 0)?;
    if with_world(lua, |w| w.is_client) {
        return Err(ScriptError(
            "InsertService cannot be used to load assets from the client".into(),
        ));
    }
    let helper = version_helper(lua)?;
    Ok(Outcome::Call(
        helper,
        MultiValue::from_vec(vec![LuaValue::Number(id as f64)]),
    ))
}

fn free_assets(a: &Args, name: &str) -> ApiResult<Outcome> {
    let _ = a.string(0)?;
    let _ = a.number(1)?;
    Err(offline(name))
}

fn get_free_decals(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    free_assets(a, "GetFreeDecals")
}

fn get_free_decals_async(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    free_assets(a, "GetFreeDecalsAsync")
}

fn get_free_models(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    free_assets(a, "GetFreeModels")
}

fn get_free_models_async(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    free_assets(a, "GetFreeModelsAsync")
}

fn get_base_categories(_: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Err(offline("GetBaseCategories"))
}

fn get_base_sets(_: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Err(offline("GetBaseSets"))
}

fn get_collection(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = a.number(0)?;
    Err(offline("GetCollection"))
}

fn get_user_categories(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = a.number(0)?;
    Err(offline("GetUserCategories"))
}

fn get_user_sets(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = a.number(0)?;
    Err(offline("GetUserSets"))
}

fn get_latest_asset_version_async(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = a.number(0)?;
    Err(offline("GetLatestAssetVersionAsync"))
}

#[cfg(test)]
mod tests {
    use rook_content::FailureKind;
    use rook_dom::Dom;

    use crate::Runtime;
    use crate::runtime::scheduler::{Clock, Queue};
    use crate::runtime::world::MessageType;

    fn step(rt: &Runtime) {
        rt.world_mut().scheduler.begin_frame();
        rt.resume_due(Queue::Legacy);
        rt.resume_due(Queue::Task);
        rt.drain_deferred();
    }

    fn finish(rt: &Runtime, frames: u32) -> Vec<String> {
        for _ in 0..frames {
            step(rt);
        }
        rt.take_log()
            .into_iter()
            .map(|e| match e.kind {
                MessageType::Error => format!("ERR {}", e.message),
                MessageType::Warning => format!("WARN {}", e.message),
                _ => e.message,
            })
            .collect()
    }

    fn run(source: &str) -> Vec<String> {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.run_source("Workspace.Script", source, None).unwrap();
        finish(&rt, 0)
    }

    fn run_waiting(source: &str) -> (Runtime, Vec<String>) {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.run_source("Workspace.Script", source, None).unwrap();
        let lines = finish(&rt, 0);
        (rt, lines)
    }

    #[test]
    fn insert_moves_an_instance_into_workspace() {
        let out = run(r#"
            local insert = game:GetService("InsertService")
            local p = Instance.new("Part")
            print("before", p.Parent)
            insert:Insert(p)
            print("after", p.Parent == workspace, p.ClassName)
            print("bad", pcall(insert.Insert, insert, "nope"))
            print("missing", pcall(insert.Insert, insert))
            "#);
        assert_eq!(
            out,
            [
                "before nil",
                "after true Part",
                "bad false Unable to cast value to Object",
                "missing false Argument 1 missing or nil",
            ]
        );
    }

    #[test]
    fn create_mesh_part_uses_local_mesh_content() {
        let out = run(r#"
            local assets = game:GetService("AssetService")
            local insert = game:GetService("InsertService")
            local mesh = assets:CreateEditableMesh()
            local a = mesh:AddVertex(Vector3.new(0, 0, 0))
            local b = mesh:AddVertex(Vector3.new(4, 0, 0))
            local c = mesh:AddVertex(Vector3.new(0, 4, 0))
            mesh:AddTriangle(a, b, c)
            local mp = insert:CreateMeshPartAsync(Content.fromObject(mesh),
                Enum.CollisionFidelity.Hull, Enum.RenderFidelity.Precise)
            print("mesh", mp.ClassName, mp.Parent == nil, mp.MeshContent.Object == mesh,
                mp.RenderFidelity.Name)
            local plain = insert:CreateMeshPartAsync(Content.fromAssetId(123),
                Enum.CollisionFidelity.Box, Enum.RenderFidelity.Automatic)
            print("asset", plain.MeshContent.Uri, plain.RenderFidelity.Name)
            "#);
        assert_eq!(
            out,
            [
                "mesh MeshPart true true Precise",
                "asset rbxassetid://123 Automatic",
            ]
        );
    }

    #[test]
    fn create_mesh_part_rejects_missing_and_malformed_content() {
        let out = run(r#"
            local assets = game:GetService("AssetService")
            local insert = game:GetService("InsertService")
            local image = assets:CreateEditableImage({Size = Vector2.new(8, 8)})
            local mesh = assets:CreateEditableMesh()
            local function attempt(f)
                local ok, err = pcall(f)
                print(ok, err)
            end
            attempt(function() return insert:CreateMeshPartAsync(Content.fromObject(image),
                Enum.CollisionFidelity.Default, Enum.RenderFidelity.Automatic) end)
            attempt(function() return insert:CreateMeshPartAsync(Content.none,
                Enum.CollisionFidelity.Default, Enum.RenderFidelity.Automatic) end)
            attempt(function() return insert:CreateMeshPartAsync("bad",
                Enum.CollisionFidelity.Default, Enum.RenderFidelity.Automatic) end)
            attempt(function() return insert:CreateMeshPartAsync(Content.fromUri("rbxrookopaque://999"),
                Enum.CollisionFidelity.Default, Enum.RenderFidelity.Automatic) end)
            local content = Content.fromObject(mesh)
            mesh:Destroy()
            attempt(function() return insert:CreateMeshPartAsync(content,
                Enum.CollisionFidelity.Default, Enum.RenderFidelity.Automatic) end)
            attempt(function() return insert:CreateMeshPartAsync(Content.fromAssetId(1)) end)
            attempt(function() return insert:CreateMeshPartAsync(5,
                Enum.CollisionFidelity.Default, Enum.RenderFidelity.Automatic) end)
            attempt(function() return insert:CreateMeshPartAsync(Content.fromAssetId(1),
                Enum.Material.Wood, Enum.RenderFidelity.Automatic) end)
            attempt(function() return insert:CreateMeshPartAsync(Content.fromAssetId(1),
                Enum.CollisionFidelity.Default, 5) end)
            "#);
        assert_eq!(
            out,
            [
                "false Mesh content must reference an EditableMesh",
                "false Mesh content must not be empty",
                "false Mesh content \"bad\" is not a valid content id",
                "false Opaque content is not held by this DataModel",
                "false Mesh content must reference an EditableMesh",
                "false Argument 2 missing or nil",
                "false Unable to cast double to ContentId",
                "false Unable to cast Material to CollisionFidelity",
                "false Unable to cast double to RenderFidelity",
            ]
        );
    }

    #[test]
    fn load_asset_version_waits_for_its_version() {
        let (rt, out) = run_waiting(
            r#"
            local ok, model = pcall(function()
                return game:GetService("InsertService"):LoadAssetVersion(77.4)
            end)
            print(ok, model.ClassName, model.Name, model.Parent)
            "#,
        );
        assert!(out.is_empty());
        let requests = rt.take_asset_version_requests();
        assert_eq!(requests.len(), 1);
        let (request, version) = requests[0];
        assert_eq!(version, 77);
        let model = rt.world_mut().dom.create_by_name("Model").unwrap();
        let part = rt.world_mut().dom.create_by_name("Part").unwrap();
        rt.world_mut().dom.set_parent(part, Some(model)).unwrap();
        rt.deliver_asset(request, Ok(model));
        assert_eq!(finish(&rt, 0), ["true Model Model nil"]);
        assert_eq!(rt.world().dom.children(model).len(), 1);
    }

    #[test]
    fn load_asset_version_reports_failures() {
        for (kind, message) in [
            (FailureKind::NotFound, "Request asset was not found"),
            (
                FailureKind::Forbidden,
                "User is not authorized to access Asset.",
            ),
            (FailureKind::Unsupported, "Request asset was not found"),
        ] {
            let (rt, out) = run_waiting(
                r#"
                local ok, err = pcall(function()
                    return game:GetService("InsertService"):LoadAssetVersion(9)
                end)
                print(ok, err)
                "#,
            );
            assert!(out.is_empty());
            let (request, version) = rt.take_asset_version_requests()[0];
            assert_eq!(version, 9);
            rt.deliver_asset(request, Err(kind));
            assert_eq!(finish(&rt, 0), [format!("false {message}")]);
        }
    }

    #[test]
    fn load_asset_version_checks_arguments_and_side() {
        let out = run(r#"
            local insert = game:GetService("InsertService")
            print(pcall(insert.LoadAssetVersion, insert))
            print(pcall(insert.LoadAssetVersion, insert, "x"))
            print(pcall(insert.LoadAssetVersion, insert, {}))
            "#);
        assert_eq!(
            out,
            [
                "false Argument 1 missing or nil",
                "false Unable to cast string to int64",
                "false Unable to cast Array to int64",
            ]
        );

        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = true;
        rt.run_source(
            "Workspace.Script",
            r#"
            print(pcall(game:GetService("InsertService").LoadAssetVersion,
                game:GetService("InsertService"), 5))
            "#,
            None,
        )
        .unwrap();
        assert_eq!(
            finish(&rt, 0),
            ["false InsertService cannot be used to load assets from the client"]
        );
        assert!(rt.take_asset_version_requests().is_empty());
    }

    #[test]
    fn approvals_check_the_id_and_change_nothing() {
        let out = run(r##"
            local insert = game:GetService("InsertService")
            for _, name in { "ApproveAssetId", "ApproveAssetVersionId" } do
                print(select("#", insert[name](insert, 5)), pcall(insert[name], insert, "7"))
                print(pcall(insert[name], insert))
                print(pcall(insert[name], insert, "x"))
                print(pcall(insert[name], insert, {}))
                print(pcall(insert[name], insert, true))
            end
            "##);
        let one = [
            "0 true",
            "false Argument 1 missing or nil",
            "false Unable to cast string to int64",
            "false Unable to cast Array to int64",
            "true",
        ];
        assert_eq!(out, [one, one].concat());
    }

    #[test]
    fn catalog_members_answer_without_inventing_results() {
        let out = run(r#"
            local insert = game:GetService("InsertService")
            local function attempt(f)
                local ok, err = pcall(f)
                print(ok, err)
            end
            attempt(function() return insert:GetFreeModelsAsync("cats", 0) end)
            attempt(function() return insert:GetFreeModels("cats", 0) end)
            attempt(function() return insert:GetFreeDecalsAsync("cats", 1) end)
            attempt(function() return insert:GetFreeDecals("cats", 1) end)
            attempt(function() return insert:GetBaseCategories() end)
            attempt(function() return insert:GetBaseSets() end)
            attempt(function() return insert:GetCollection(2) end)
            attempt(function() return insert:GetUserCategories(3) end)
            attempt(function() return insert:GetUserSets(3) end)
            attempt(function() return insert:GetLatestAssetVersionAsync(4) end)
            print("args", pcall(insert.GetFreeModelsAsync, insert))
            print("page", pcall(insert.GetFreeModelsAsync, insert, "cats", "x"))
            print("collection", pcall(insert.GetCollection, insert, "x"))
            "#);
        assert_eq!(
            out,
            [
                "false InsertService:GetFreeModelsAsync requires Roblox web services and is not available offline",
                "false InsertService:GetFreeModels requires Roblox web services and is not available offline",
                "false InsertService:GetFreeDecalsAsync requires Roblox web services and is not available offline",
                "false InsertService:GetFreeDecals requires Roblox web services and is not available offline",
                "false InsertService:GetBaseCategories requires Roblox web services and is not available offline",
                "false InsertService:GetBaseSets requires Roblox web services and is not available offline",
                "false InsertService:GetCollection requires Roblox web services and is not available offline",
                "false InsertService:GetUserCategories requires Roblox web services and is not available offline",
                "false InsertService:GetUserSets requires Roblox web services and is not available offline",
                "false InsertService:GetLatestAssetVersionAsync requires Roblox web services and is not available offline",
                "args false Argument 1 missing or nil",
                "page false Unable to cast string to int",
                "collection false Unable to cast string to int64",
            ]
        );
    }

    #[test]
    fn restricted_members_stay_denied_to_game_scripts() {
        let out = run(r#"
            local insert = game:GetService("InsertService")
            print(pcall(function() return insert:LoadLocalAsset("asset") end))
            print(pcall(function() return insert:GetLocalFileContents("asset") end))
            "#);
        assert_eq!(
            out,
            [
                "false The current thread cannot call 'LoadLocalAsset' (lacking capability RobloxScript)",
                "false The current thread cannot call 'GetLocalFileContents' (lacking capability RobloxScript)",
            ]
        );
    }
}
