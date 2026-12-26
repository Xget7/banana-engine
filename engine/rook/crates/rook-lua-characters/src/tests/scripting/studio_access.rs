use crate::tests::*;

fn expect_client(source: &str, frames: u32, lines: &[&str]) {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source("Workspace.LocalScript", source, None)
        .unwrap();
    let out = finish(&rt, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn a_member_refuses_its_declared_arguments_in_order_before_it_runs() {
    expect(
        r#"
        local function try(object, method, ...)
            local ok, why = pcall(object[method], object, ...)
            print(ok and "ok" or why)
        end
        local folder = Instance.new("Folder")
        local run = game:GetService("RunService")
        try(run, "UnbindFromRenderStep")
        try(run, "BindToRenderStep", "step")
        try(run, "BindToRenderStep", newproxy())
        try(folder, "GetAttribute")
        try(folder, "IsA", newproxy())
        try(workspace, "Spherecast")
        try(game:GetService("TweenService"), "Create", folder)
        try(folder, "SetAttribute", "a")
        try(Instance.new("Keyframe"), "AddPose", newproxy())
        "#,
        0,
        &[
            "Argument 1 missing or nil",
            "Argument 2 missing or nil",
            "Argument 2 missing or nil",
            "Argument 1 missing or nil",
            "ok",
            "Argument 1 missing or nil",
            "Argument 2 missing or nil",
            "ok",
            "ok",
        ],
    );
}

#[test]
fn a_remote_without_a_parent_takes_a_call_from_either_side() {
    let calls = r#"
        local remote = Instance.new("RemoteEvent")
        local asked = Instance.new("RemoteFunction")
        local function try(f)
            local ok, message = pcall(f)
            print(ok or (string.gsub(message, "^[^%s]+:%d+: ", "")))
        end
    "#;
    expect(
        &format!(
            r#"{calls}
            try(function() remote:FireServer() end)
            try(function() remote:FireClient(Instance.new("Folder")) end)
            task.spawn(function() print("answered", asked:InvokeServer()) end)
            try(function() asked:InvokeClient(Instance.new("Folder")) end)
            "#
        ),
        3,
        &[
            "true",
            "true",
            "Argument 1 is invalid: expected 'Player' instance type",
        ],
    );
    expect_client(
        &format!(
            r#"{calls}
            try(function() remote:FireAllClients() end)
            try(function() remote:FireClient(Instance.new("Folder")) end)
            try(function() asked:InvokeClient(Instance.new("Folder")) end)
            try(function() Instance.new("Part"):GetNetworkOwner() end)
            "#
        ),
        3,
        &[
            "true",
            "true",
            "Argument 1 is invalid: expected 'Player' instance type",
            "Can only call Network Ownership API on a part that is descendent of Workspace",
        ],
    );
}
