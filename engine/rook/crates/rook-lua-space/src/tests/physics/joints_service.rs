use crate::tests::*;

fn command_bar(source: &str) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in("CommandBar", "CommandBar", source)
        .unwrap();
    rt.take_log().into_iter().map(|e| e.message).collect()
}

/// JointsService's join-after-move methods validate their Instance
/// arguments, create surface joints between the assigned parts from the
/// command bar only after CreateJoinAfterMoveJoints, keep repeated Creates
/// idempotent and let ClearJoinAfterMoveJoints remove what they made.
#[test]
fn joints_service_join_after_move_joins_and_clears() {
    let out = command_bar(
        r#"
        local js = game:GetService("JointsService")
        local function block(name, x)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Size = Vector3.new(2, 2, 2)
            p.Position = Vector3.new(x, 1000, 0)
            p.RightSurface = Enum.SurfaceType.Weld
            p.LeftSurface = Enum.SurfaceType.Weld
            p.Parent = workspace
            return p
        end
        local a = block("A", 0)
        local b = block("B", 2)
        local c = block("C", 4)
        js:SetJoinAfterMoveTarget(a)
        js:SetJoinAfterMoveInstance(b)
        js:ShowPermissibleJoints()
        print("shown", #a:GetJoints(), #b:GetJoints())
        js:CreateJoinAfterMoveJoints()
        local list = a:GetJoints()
        local j = list[1]
        print("created", #list, j and j.ClassName, j and j.Part0 == a, j and j.Part1 == b)
        js:CreateJoinAfterMoveJoints()
        print("again", #a:GetJoints(), #b:GetJoints())
        js:ClearJoinAfterMoveJoints()
        print("cleared", #a:GetJoints(), #b:GetJoints())
        js:ClearJoinAfterMoveJoints()
        print("clear2", #a:GetJoints())
        print("missing", pcall(js.SetJoinAfterMoveTarget, js))
        print("bad arg", pcall(js.SetJoinAfterMoveInstance, js, "x"))
        print("nil target", pcall(js.SetJoinAfterMoveTarget, js, nil))
        print("no refs", pcall(js.ShowPermissibleJoints, js), pcall(js.CreateJoinAfterMoveJoints, js))
        local ok, err = pcall(function() return a:ShowPermissibleJoints() end)
        print("denied", ok, string.find(err, "not a valid member", 1, true) ~= nil)
        "#,
    );
    assert_eq!(
        out,
        [
            "shown 0 0",
            "created 1 Weld true true",
            "again 1 1",
            "cleared 0 0",
            "clear2 0",
            "missing false Argument 1 missing or nil",
            "bad arg false Unable to cast value to Object",
            "nil target true",
            "no refs true true",
            "denied false true",
        ]
    );
}

/// In the command bar, only Workspace parts join; assigned parts outside it
/// or inside a WorldModel are ignored.
#[test]
fn joints_service_ignores_non_workspace_parts() {
    let out = command_bar(
        r#"
        local js = game:GetService("JointsService")
        local a = Instance.new("Part")
        a.Anchored = true
        a.Size = Vector3.new(2, 2, 2)
        a.RightSurface = Enum.SurfaceType.Weld
        a.Parent = workspace
        local b = Instance.new("Part")
        b.Anchored = true
        b.Size = Vector3.new(2, 2, 2)
        b.LeftSurface = Enum.SurfaceType.Weld
        b.Parent = workspace
        js:SetJoinAfterMoveTarget(a)
        js:SetJoinAfterMoveInstance(b)
        js:ShowPermissibleJoints()
        js:CreateJoinAfterMoveJoints()
        print("outside", #a:GetJoints())
        local wm = Instance.new("WorldModel")
        wm.Parent = game:GetService("ReplicatedStorage")
        a.Parent = wm
        b.Parent = wm
        js:ClearJoinAfterMoveJoints()
        js:ShowPermissibleJoints()
        js:CreateJoinAfterMoveJoints()
        print("worldmodel", #a:GetJoints())
        "#,
    );
    assert_eq!(out, ["outside 0", "worldmodel 0"]);
}

#[test]
fn joints_service_join_after_move_is_noop_in_play_scripts() {
    let source = r#"
        local js = game:GetService("JointsService")
        local function block(name, x)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Size = Vector3.new(2, 2, 2)
            p.Position = Vector3.new(x, 1000, 0)
            p.RightSurface = Enum.SurfaceType.Weld
            p.LeftSurface = Enum.SurfaceType.Weld
            p.Parent = workspace
            return p
        end
        local a = block("A", 0)
        local b = block("B", 2)
        js:SetJoinAfterMoveTarget(a)
        js:SetJoinAfterMoveInstance(b)
        print("show", pcall(function() js:ShowPermissibleJoints() end), #a:GetJoints(), #b:GetJoints())
        print("create", pcall(function() js:CreateJoinAfterMoveJoints() end), #a:GetJoints(), #b:GetJoints())
        print("again", pcall(function() js:CreateJoinAfterMoveJoints() end), #a:GetJoints(), #b:GetJoints())
        print("clear", pcall(function() js:ClearJoinAfterMoveJoints() end), #a:GetJoints(), #b:GetJoints())
        print("missing", pcall(js.SetJoinAfterMoveTarget, js))
        print("bad arg", pcall(js.SetJoinAfterMoveInstance, js, "x"))
        local ok, err = pcall(function() return a:ShowPermissibleJoints() end)
        print("denied", ok, string.find(err, "not a valid member", 1, true) ~= nil)
        "#;
    for is_client in [false, true] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = is_client;
        rt.run_source("Workspace.Script", source, None).unwrap();
        let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
        assert_eq!(
            out,
            [
                "show true 0 0",
                "create true 0 0",
                "again true 0 0",
                "clear true 0 0",
                "missing false Argument 1 missing or nil",
                "bad arg false Unable to cast value to Object",
                "denied false true",
            ]
        );
    }
}
