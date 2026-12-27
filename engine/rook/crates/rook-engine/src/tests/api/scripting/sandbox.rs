use crate::tests::api::*;
use rbx_types::SecurityCapabilities;
use rook_dom::{Dom, InstanceId};
use rook_lua::Runtime;
use rook_lua::runtime::scheduler::Clock;
use rook_types::Value;

fn new_world(client: bool) -> Runtime {
    let mut dom = Dom::new();
    for service in [
        "Workspace",
        "ReplicatedStorage",
        "ServerScriptService",
        "Players",
        "StarterGui",
    ] {
        dom.get_service(service).unwrap();
    }
    let sss = dom.get_service("ServerScriptService").unwrap();
    dom.set_property_by_name(sss, "LoadStringEnabled", Value::Bool(true))
        .unwrap();
    let players = dom.find_service("Players").unwrap();
    let player = dom.create_by_name("Player").unwrap();
    dom.set_name(player, "Bob".into()).unwrap();
    dom.set_property_by_name(player, "UserId", Value::Int64(1))
        .unwrap();
    dom.set_parent(player, Some(players)).unwrap();
    let gui = dom.create_by_name("PlayerGui").unwrap();
    dom.set_parent(gui, Some(player)).unwrap();
    if client {
        dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
            .unwrap();
    }
    let rt = new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = client;
    rt.world_mut().runs_scripts = true;
    rt
}

fn service(rt: &Runtime, name: &str) -> InstanceId {
    rt.world_mut().dom.get_service(name).unwrap()
}

fn make(rt: &Runtime, parent: InstanceId, class: &str, name: &str) -> InstanceId {
    let mut w = rt.world_mut();
    let id = w.dom.create_by_name(class).unwrap();
    w.dom.set_name(id, name.into()).unwrap();
    w.dom.set_parent(id, Some(parent)).unwrap();
    id
}

fn source(rt: &Runtime, id: InstanceId, source: &str) {
    rt.world_mut()
        .dom
        .set_property_by_name(id, "Source", Value::String(source.into()))
        .unwrap();
}

fn sandbox(rt: &Runtime, id: InstanceId, bits: u64) {
    let mut w = rt.world_mut();
    w.dom
        .set_property_by_name(id, "Sandboxed", Value::Bool(true))
        .unwrap();
    w.dom
        .set_property_by_name(
            id,
            "Capabilities",
            Value::SecurityCapabilities(SecurityCapabilities::from_bits(bits)),
        )
        .unwrap();
}

fn capabilities(rt: &Runtime, id: InstanceId, bits: u64) {
    rt.world_mut()
        .dom
        .set_property_by_name(
            id,
            "Capabilities",
            Value::SecurityCapabilities(SecurityCapabilities::from_bits(bits)),
        )
        .unwrap();
}

fn model(rt: &Runtime, bits: u64) -> InstanceId {
    let workspace = service(rt, "Workspace");
    let model = make(rt, workspace, "Model", "Free");
    sandbox(rt, model, bits);
    model
}

fn script(rt: &Runtime, parent: InstanceId, class: &str, name: &str, code: &str) -> InstanceId {
    let id = make(rt, parent, class, name);
    source(rt, id, code);
    id
}

fn start(rt: &Runtime, id: InstanceId) {
    assert!(rt.run_script(id));
}

fn sandboxed(rt: &Runtime, bits: u64, code: &str) {
    let model = model(rt, bits);
    let id = script(rt, model, "Script", "Code", code);
    capabilities(rt, id, bits);
    start(rt, id);
}

fn output(rt: &Runtime) -> Vec<String> {
    finish(rt, 6)
}

#[test]
fn a_sandboxed_script_still_plays_the_game() {
    let rt = new_world(false);
    sandboxed(
        &rt,
        0,
        r#"
        local Players = game:GetService("Players")
        local player = Players:FindFirstChild("Bob")
        print(#Players:GetPlayers(), player.PlayerGui.Name, workspace.Free.Name)
        local part = Instance.new("Part", workspace)
        print(part:Clone().ClassName)
        local http = game:GetService("HttpService")
        print(http:JSONEncode({1}), http:JSONDecode("[2]")[1], #http:GenerateGUID(), http:UrlEncode("a b"))
        local remote = Instance.new("RemoteEvent", workspace)
        remote:FireAllClients(1)
        Instance.new("Sound", part):Play()
        "#,
    );
    assert_eq!(output(&rt), ["1 PlayerGui Free", "Part", "[1] 2 38 a%20b"]);
}

fn write_refused(name: &str) -> String {
    format!("The current thread cannot write '{name}' (lacking capability CapabilityControl)")
}

#[test]
fn sandboxed_and_capabilities_cannot_be_written() {
    let rt = new_world(false);
    sandboxed(
        &rt,
        0,
        r#"
        local m = script.Parent
        local function try(f)
            print(select(2, pcall(f)))
        end
        try(function() m.Sandboxed = false end)
        try(function() m.Capabilities = SecurityCapabilities.new(Enum.SecurityCapability.Network) end)
        try(function() script.Sandboxed = false end)
        try(function() Instance.new("Folder").Sandboxed = true end)
        try(function() m:ResetPropertyToDefault("Sandboxed") end)
        try(function() m:ResetPropertyToDefault("Capabilities") end)
        local tweens = game:GetService("TweenService")
        pcall(function()
            tweens:Create(m, TweenInfo.new(0.05), {Sandboxed = false}):Play()
        end)
        task.wait(0.3)
        print(m.Sandboxed)
        "#,
    );
    let sandboxed = write_refused("Sandboxed");
    let capabilities = write_refused("Capabilities");
    assert_eq!(
        finish(&rt, 40),
        [
            sandboxed.clone(),
            capabilities.clone(),
            sandboxed.clone(),
            sandboxed.clone(),
            sandboxed,
            capabilities,
            "true".to_owned(),
        ]
    );
    let dom_model = {
        let w = rt.world_mut();
        let workspace = w.dom.find_service("Workspace").unwrap();
        let model = w.dom.find_first_child(workspace, "Free", false).unwrap();
        w.dom.bool_property(model, "Sandboxed")
    };
    assert_eq!(dom_model, Some(true));
}
