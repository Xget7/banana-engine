//! Workspace members added for BE-111: awake-part count, physics FPS and
//! throttling, JoinToOutsiders and UnjoinFromOutsiders, and the properties
//! the pinned reflection snapshot keeps unavailable to scripts.

use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::Dom;

fn lines(rt: &Runtime) -> Vec<String> {
    rt.take_log().into_iter().map(|e| e.message).collect()
}

fn advance_physics(rt: &Runtime, frames: u32) {
    for _ in 0..frames {
        {
            let mut w = rt.world_mut();
            let w = &mut *w;
            w.physics.sync(&mut w.dom);
            w.physics.step(1.0 / 60.0);
            w.physics.write_back(&mut w.dom);
        }
        step(rt);
    }
}

#[test]
fn workspace_status_reports_awake_parts_fps_and_throttling() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local floor = Instance.new("Part")
        floor.Name = "Floor"
        floor.Anchored = true
        floor.Size = Vector3.new(40, 1, 40)
        floor.Position = Vector3.new(0, 0, 0)
        floor.Parent = workspace
        local block = Instance.new("Part")
        block.Name = "Block"
        block.Anchored = false
        block.Size = Vector3.new(2, 2, 2)
        block.Position = Vector3.new(0, 6, 0)
        block.Parent = workspace
        print("start", workspace:GetNumAwakeParts(), workspace:GetPhysicsThrottling())
        local fps = workspace:GetRealPhysicsFPS()
        print("fps", type(fps), fps > 0)
        print("extra", pcall(function() return workspace:GetNumAwakeParts(1, 2) end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        ["start 1 100", "fps number true", "extra true 1",]
    );
    advance_physics(&rt, 180);
    rt.run_source(
        "Workspace.Script",
        r#"
        print("rest",
            workspace:GetNumAwakeParts(),
            workspace:GetPhysicsThrottling(),
            math.floor(workspace:GetRealPhysicsFPS() + 0.5))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(lines(&rt), ["rest 0 100 60"]);
}

#[test]
fn workspace_unavailable_and_unlisted_properties_stay_denied() {
    let names = [
        "AvatarUnificationMode",
        "EnableSLIMAvatars",
        "FluidForces",
        "IKControlConstraintSupport",
        "ImprovedPhysicsReplication",
        "LayeredClothingCacheOptimizations",
        "MeshPartHeadsAndAccessories",
        "MeshStreamingAndImprovedLods",
        "ModelStreamingBehavior",
        "NextGenerationReplication",
        "NextGenerationReplicationAlias",
        "PathfindingUseImprovedSearch",
        "PhysicsSteppingMethod",
        "PlayerCharacterDestroyBehavior",
        "PlayerScriptsUseInputActionSystemAlias",
        "PredictiveStreamingMode",
        "RejectCharacterDeletions",
        "RenderingCacheOptimizations",
        "SandboxedInstanceMode",
        "SignalBehavior",
        "SignalBehaviorAlias",
        "StreamingEnabledAlias",
        "StreamingIntegrityMode",
        "StreamingMinRadius",
        "StreamingTargetRadius",
        "StreamOutBehavior",
        "TouchesUseCollisionGroups",
        "UseFixedSimulation",
        "UseFixedSimulationAlias",
        "UseNewLuauTypeSolver",
    ];
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let list = names
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(", ");
    rt.run_source(
        "Workspace.Script",
        &format!(
            r#"
            local names = {{{list}, "NextGenerationPhysicsSolver"}}
            local denied = 0
            local wrong = {{}}
            for _, name in ipairs(names) do
                local okRead = pcall(function() return workspace[name] end)
                local okWrite = pcall(function() workspace[name] = true end)
                if not okRead and not okWrite then
                    denied += 1
                else
                    wrong[#wrong + 1] = name
                end
            end
            print("denied", denied, #names, #wrong)
            local ok, err = pcall(function() return workspace.StreamingMinRadius end)
            print("read", ok, err)
            local ok2, err2 = pcall(function() workspace.NextGenerationPhysicsSolver = 1 end)
            print("write", ok2, err2)
            print("unlisted", pcall(function() return workspace.FluidForces end))
            "#
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "denied 31 31 0",
            "read false The current thread cannot read 'StreamingMinRadius' (lacking capability PluginOrOpenCloud)",
            "write false The current thread cannot write 'NextGenerationPhysicsSolver' (lacking capability PluginOrOpenCloud)",
            "unlisted false FluidForces is not a valid member of Workspace \"Workspace\"",
        ]
    );
}

#[test]
fn workspace_join_and_unjoin_respect_selection_and_world_models() {
    expect(
        r#"
        local function box(name, x, y, z, parent)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Size = Vector3.new(2, 2, 2)
            p.Position = Vector3.new(x, y, z)
            for _, face in ipairs({ "Top", "Bottom", "Left", "Right", "Front", "Back" }) do
                p[face .. "Surface"] = Enum.SurfaceType.Weld
            end
            p.Parent = parent or workspace
            return p
        end
        local function joints(p)
            local out = {}
            for _, j in ipairs(p:GetJoints()) do
                local other = (j.Part0 == p) and j.Part1 or j.Part0
                out[#out + 1] = j.ClassName .. ":" .. other.Name
            end
            table.sort(out)
            return #out == 0 and "-" or table.concat(out, ",")
        end
        local A = box("A", 0, 0, 0)
        local B = box("B", 0, 2, 0)
        local C = box("C", 2, 0, 0)
        local wm = Instance.new("WorldModel")
        wm.Parent = workspace
        local D = box("D", 0, -2, 0, wm)
        print("initial", joints(A), joints(B), joints(C), joints(D))
        workspace:JoinToOutsiders({ A }, Enum.JointCreationMode.All)
        print("join A", joints(A), joints(B), joints(C), joints(D))
        workspace:UnjoinFromOutsiders({ A, B })
        print("unjoin A B", joints(A), joints(B), joints(C))
        workspace:JoinToOutsiders({ A, B }, Enum.JointCreationMode.Surface)
        print("join AB outsiders", joints(A), joints(B), joints(C))
        workspace:UnjoinFromOutsiders({ A, C })
        print("unjoin A C", joints(A), joints(B), joints(C))
        workspace:UnjoinFromOutsiders({ A })
        print("unjoin A", joints(A), joints(B), joints(C))
        workspace:JoinToOutsiders({ A, B }, Enum.JointCreationMode.None)
        print("none", joints(A), joints(B), joints(C))
        workspace:JoinToOutsiders({ wm }, Enum.JointCreationMode.All)
        print("model select", joints(A), joints(B), joints(C), joints(D))
        workspace:UnjoinFromOutsiders({ wm })
        print("model unjoin", joints(A), joints(D))
        "#,
        0,
        &[
            "initial - - - -",
            "join A Weld:B,Weld:C Weld:A Weld:A -",
            "unjoin A B Weld:B Weld:A -",
            "join AB outsiders Weld:B,Weld:C Weld:A Weld:A",
            "unjoin A C Weld:C - Weld:A",
            "unjoin A - - -",
            "none - - -",
            "model select - - - -",
            "model unjoin - -",
        ],
    );
}

#[test]
fn workspace_join_and_unjoin_argument_errors() {
    expect(
        r#"
        local function try(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        try("join nil objects", function()
            workspace:JoinToOutsiders(nil, Enum.JointCreationMode.All)
        end)
        try("join bad objects", function()
            workspace:JoinToOutsiders("A", Enum.JointCreationMode.All)
        end)
        try("join bad object item", function()
            workspace:JoinToOutsiders({ 5 }, Enum.JointCreationMode.All)
        end)
        try("join missing mode", function()
            workspace:JoinToOutsiders({})
        end)
        try("join bad mode string", function()
            workspace:JoinToOutsiders({}, "All")
        end)
        try("join unknown mode string", function()
            workspace:JoinToOutsiders({}, "Nope")
        end)
        try("join bad mode number", function()
            workspace:JoinToOutsiders({}, 5)
        end)
        try("unjoin bad objects", function()
            workspace:UnjoinFromOutsiders("A")
        end)
        try("unjoin nil objects", function()
            workspace:UnjoinFromOutsiders(nil)
        end)
        try("unjoin bad item", function()
            workspace:UnjoinFromOutsiders({ {} })
        end)
        "#,
        0,
        &[
            "join nil objects false Expected table argument, got nil",
            "join bad objects false Expected table argument, got string",
            "join bad object item false Unable to cast value to Object",
            "join missing mode false Argument 2 missing or nil",
            "join bad mode string true nil",
            "join unknown mode string false Unable to cast string to JointCreationMode",
            "join bad mode number false Unable to cast double to JointCreationMode",
            "unjoin bad objects false Expected table argument, got string",
            "unjoin nil objects false Expected table argument, got nil",
            "unjoin bad item false Unable to cast value to Object",
        ],
    );
}

fn check_invalid_table_arguments_leave_joints_unchanged(is_client: bool) {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    if is_client {
        rt.world_mut().is_client = true;
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local function box(name, x, y, z)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Size = Vector3.new(2, 2, 2)
            p.Position = Vector3.new(x, y, z)
            for _, face in ipairs({ "Top", "Bottom", "Left", "Right", "Front", "Back" }) do
                p[face .. "Surface"] = Enum.SurfaceType.Weld
            end
            p.Parent = workspace
            return p
        end
        local function joints(p)
            local out = {}
            for _, j in ipairs(p:GetJoints()) do
                local other = (j.Part0 == p) and j.Part1 or j.Part0
                out[#out + 1] = j.ClassName .. ":" .. other.Name
            end
            table.sort(out)
            return #out == 0 and "-" or table.concat(out, ",")
        end
        local A = box("A", 0, 0, 0)
        local B = box("B", 0, 2, 0)
        local C = box("C", 2, 0, 0)
        local function state(label)
            print(label, joints(A), joints(B), joints(C))
        end
        local function attempt(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        state("initial")
        attempt("join nil", function()
            workspace:JoinToOutsiders(nil, Enum.JointCreationMode.All)
        end)
        attempt("join string", function()
            workspace:JoinToOutsiders("A", Enum.JointCreationMode.All)
        end)
        attempt("join bad item", function()
            workspace:JoinToOutsiders({ 5 }, Enum.JointCreationMode.All)
        end)
        state("after bad join")
        workspace:JoinToOutsiders({ A }, Enum.JointCreationMode.All)
        state("joined")
        attempt("unjoin nil", function()
            workspace:UnjoinFromOutsiders(nil)
        end)
        attempt("unjoin string", function()
            workspace:UnjoinFromOutsiders("A")
        end)
        attempt("unjoin bad item", function()
            workspace:UnjoinFromOutsiders({ {} })
        end)
        state("after bad unjoin")
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "initial - - -",
            "join nil false Expected table argument, got nil",
            "join string false Expected table argument, got string",
            "join bad item false Unable to cast value to Object",
            "after bad join - - -",
            "joined Weld:B,Weld:C Weld:A Weld:A",
            "unjoin nil false Expected table argument, got nil",
            "unjoin string false Expected table argument, got string",
            "unjoin bad item false Unable to cast value to Object",
            "after bad unjoin Weld:B,Weld:C Weld:A Weld:A",
        ]
    );
}

#[test]
fn workspace_invalid_table_arguments_leave_joints_unchanged_on_server() {
    check_invalid_table_arguments_leave_joints_unchanged(false);
}

#[test]
fn workspace_invalid_table_arguments_leave_joints_unchanged_on_client() {
    check_invalid_table_arguments_leave_joints_unchanged(true);
}

#[test]
fn workspace_physics_members_run_on_a_client() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Script",
        r#"
        local a = Instance.new("Part")
        a.Name = "A"
        a.Anchored = true
        a.Size = Vector3.new(2, 2, 2)
        a.TopSurface = Enum.SurfaceType.Weld
        a.Parent = workspace
        local b = Instance.new("Part")
        b.Name = "B"
        b.Anchored = true
        b.Size = Vector3.new(2, 2, 2)
        b.Position = Vector3.new(0, 2, 0)
        b.BottomSurface = Enum.SurfaceType.Weld
        b.Parent = workspace
        print("status", type(workspace:GetNumAwakeParts()), workspace:GetPhysicsThrottling())
        workspace:JoinToOutsiders({ a }, Enum.JointCreationMode.All)
        print("joined", #a:GetJoints(), #b:GetJoints())
        workspace:UnjoinFromOutsiders({ a })
        print("unjoined", #a:GetJoints(), #b:GetJoints())
        print("fps", workspace:GetRealPhysicsFPS() >= 0)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "status number 100",
            "joined 1 1",
            "unjoined 0 0",
            "fps true"
        ]
    );
}

fn check_physics_throttling_units_and_denial(is_client: bool) {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    if is_client {
        rt.world_mut().is_client = true;
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local value = workspace:GetPhysicsThrottling()
        print("integer", type(value) == "number" and value == math.floor(value))
        print("percent", value >= 0 and value <= 100, value)
        print("repeated", workspace:GetPhysicsThrottling() == value)
        print("extra args", workspace:GetPhysicsThrottling("extra") == value)
        local folder = Instance.new("Folder")
        local ok, err = pcall(function()
            return folder:GetPhysicsThrottling()
        end)
        print("wrong receiver", ok, err)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "integer true",
            "percent true 100",
            "repeated true",
            "extra args true",
            "wrong receiver false GetPhysicsThrottling is not a valid member of Folder \"Folder\"",
        ]
    );
}

#[test]
fn workspace_physics_throttling_units_and_denial_on_server() {
    check_physics_throttling_units_and_denial(false);
}

#[test]
fn workspace_physics_throttling_units_and_denial_on_client() {
    check_physics_throttling_units_and_denial(true);
}

fn workspace_authority_mode_automatic_reads_on_server_and_client(is_client: bool) {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    if is_client {
        rt.world_mut().is_client = true;
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local first = workspace.AuthorityMode
        local second = workspace.AuthorityMode
        print("read", typeof(first), tostring(first), first == second)
        print("index", workspace["AuthorityMode"] == Enum.AuthorityMode.Automatic)
        local ok, err = pcall(function()
            workspace.AuthorityMode = Enum.AuthorityMode.Server
        end)
        print("write", ok, err)
        print("kept", workspace.AuthorityMode == Enum.AuthorityMode.Automatic)
        local blocked, denied = pcall(function()
            workspace.PlayerScriptsUseInputActionSystem = true
        end)
        print("control write", blocked, denied)
        local readBack, readErr = pcall(function()
            return workspace.PlayerScriptsUseInputActionSystem
        end)
        print("control read", readBack, readErr)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "read EnumItem Enum.AuthorityMode.Automatic true",
            "index true",
            "write false The current thread cannot write 'AuthorityMode' (lacking capability PluginOrOpenCloud)",
            "kept true",
            "control write false The current thread cannot write 'PlayerScriptsUseInputActionSystem' (lacking capability RobloxScript)",
            "control read false The current thread cannot read 'PlayerScriptsUseInputActionSystem' (lacking capability RobloxScript)",
        ]
    );
}

#[test]
fn workspace_authority_mode_automatic_reads_on_server() {
    workspace_authority_mode_automatic_reads_on_server_and_client(false);
}

#[test]
fn workspace_authority_mode_automatic_reads_on_client() {
    workspace_authority_mode_automatic_reads_on_server_and_client(true);
}

#[test]
fn workspace_authority_mode_reads_stored_value_and_keeps_it_after_denied_write() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        let ws = w.dom.find_service("Workspace").unwrap();
        w.dom
            .set_property_by_name(ws, "AuthorityMode", rook_types::Value::Enum(0))
            .unwrap();
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local first = workspace.AuthorityMode
        local second = workspace.AuthorityMode
        print("stored", tostring(first), first == second, first == Enum.AuthorityMode.Server)
        local ok, err = pcall(function()
            workspace.AuthorityMode = Enum.AuthorityMode.Automatic
        end)
        print("write", ok, err)
        print("still", workspace.AuthorityMode == Enum.AuthorityMode.Server)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "stored Enum.AuthorityMode.Server true true",
            "write false The current thread cannot write 'AuthorityMode' (lacking capability PluginOrOpenCloud)",
            "still true",
        ]
    );
    {
        let mut w = rt.world_mut();
        let ws = w.dom.find_service("Workspace").unwrap();
        w.dom
            .set_property_by_name(ws, "AuthorityMode", rook_types::Value::Enum(1))
            .unwrap();
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        print("changed", tostring(workspace.AuthorityMode))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(lines(&rt), ["changed Enum.AuthorityMode.Automatic"]);
}

#[test]
fn distributed_game_time_drops_a_written_value_at_the_next_frame() {
    expect(
        r#"
        local start = workspace.DistributedGameTime
        task.wait(0.5)
        local passed = workspace.DistributedGameTime - start
        print(passed > 0.49, passed < 0.6, workspace.DistributedGameTime == time())
        print(pcall(function() workspace.DistributedGameTime = 5000 end))
        print(workspace.DistributedGameTime)
        for _ = 1, 3 do
            game:GetService("RunService").Heartbeat:Wait()
            print(workspace.DistributedGameTime == time())
        end
        "#,
        90,
        &["true true true", "true", "5000", "true", "true", "true"],
    );
}

#[test]
fn terrain_extents_and_region_sizes_read_as_in_studio() {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let terrain = dom.create_by_name("Terrain").unwrap();
    dom.set_parent(terrain, Some(workspace)).unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local ok, got = pcall(function() workspace.Terrain.MaxExtents = "banana" end)
        print((string.gsub(got, "^[^\n]-:%d+: ", "")))
        print(Instance.new("TerrainRegion").SizeInCells)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "Unable to set property MaxExtents, type Region3int16",
            "1, 1, 1"
        ]
    );
}
