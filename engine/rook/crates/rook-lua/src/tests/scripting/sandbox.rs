use rbx_types::SecurityCapabilities;
use rook_dom::{Dom, InstanceId};
use rook_types::Value;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

const NETWORK: u64 = 1 << 23;
const DATA_STORE: u64 = 1 << 22;
const LOAD_STRING: u64 = 1 << 17;
const LOAD_ASSET: u64 = 1 << 16;
const CONTROL: u64 = 1 << 35;
const CONSEQUENCES: u64 = 1 << 51;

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
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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

fn ordinary(rt: &Runtime, name: &str, code: &str) {
    rt.run_source(&format!("ServerScriptService.{name}"), code, None)
        .unwrap();
}

fn output(rt: &Runtime) -> Vec<String> {
    finish(rt, 6)
}

fn refused(name: &str, capability: &str) -> String {
    format!("The current thread cannot call '{name}' (lacking capability {capability})")
}

fn write_refused(name: &str) -> String {
    format!("The current thread cannot write '{name}' (lacking capability CapabilityControl)")
}

fn environment_refused(name: &str) -> String {
    format!(
        "The current thread cannot call '{name}' - the target uses APIs not available in the current sandbox"
    )
}

const TRY: &str = r#"
local function try(label, f)
    local ok, err = pcall(f)
    print(label, ok, tostring(err))
end
local Players = game:GetService("Players")
local http = game:GetService("HttpService")
local player = Players:FindFirstChild("Bob")
"#;

const STORES: &str = r#"
local data = game:GetService("DataStoreService")
shared.store = data:GetDataStore("a")
shared.ordered = data:GetOrderedDataStore("b")
local memory = game:GetService("MemoryStoreService")
shared.queue = memory:GetQueue("q")
shared.sorted = memory:GetSortedMap("s")
shared.hash = memory:GetHashMap("h")
"#;

type Call = (&'static str, &'static str, &'static str);

const SERVER_CALLS: &[Call] = &[
    ("GetAsync", "Network", "http:GetAsync('http://a')"),
    ("PostAsync", "Network", "http:PostAsync('http://a', 'b')"),
    (
        "RequestAsync",
        "Network",
        "http:RequestAsync({Url='http://a'})",
    ),
    ("GetSecret", "Network", "http:GetSecret('k')"),
    (
        "CreateWebStreamClient",
        "Network",
        "http:CreateWebStreamClient(nil, {})",
    ),
    (
        "GetDataStore",
        "DataStore",
        "game:GetService('DataStoreService'):GetDataStore('a')",
    ),
    (
        "GetGlobalDataStore",
        "DataStore",
        "game:GetService('DataStoreService'):GetGlobalDataStore()",
    ),
    (
        "GetOrderedDataStore",
        "DataStore",
        "game:GetService('DataStoreService'):GetOrderedDataStore('a')",
    ),
    (
        "ListDataStoresAsync",
        "DataStore",
        "game:GetService('DataStoreService'):ListDataStoresAsync()",
    ),
    ("GetAsync", "DataStore", "shared.store:GetAsync('k')"),
    ("SetAsync", "DataStore", "shared.store:SetAsync('k', 1)"),
    (
        "UpdateAsync",
        "DataStore",
        "shared.store:UpdateAsync('k', function() return 1 end)",
    ),
    (
        "IncrementAsync",
        "DataStore",
        "shared.store:IncrementAsync('k')",
    ),
    ("RemoveAsync", "DataStore", "shared.store:RemoveAsync('k')"),
    ("ListKeysAsync", "DataStore", "shared.store:ListKeysAsync()"),
    (
        "GetSortedAsync",
        "DataStore",
        "shared.ordered:GetSortedAsync(false, 10)",
    ),
    (
        "GetQueue",
        "DataStore",
        "game:GetService('MemoryStoreService'):GetQueue('a')",
    ),
    (
        "GetSortedMap",
        "DataStore",
        "game:GetService('MemoryStoreService'):GetSortedMap('a')",
    ),
    (
        "GetHashMap",
        "DataStore",
        "game:GetService('MemoryStoreService'):GetHashMap('a')",
    ),
    (
        "GetDistributedCounter",
        "DataStore",
        "game:GetService('MemoryStoreService'):GetDistributedCounter('a')",
    ),
    ("AddAsync", "DataStore", "shared.queue:AddAsync(1, 10)"),
    (
        "SetAsync",
        "DataStore",
        "shared.sorted:SetAsync('k', 1, 10)",
    ),
    ("GetAsync", "DataStore", "shared.hash:GetAsync('k')"),
    (
        "PublishAsync",
        "ServerCommunication",
        "game:GetService('MessagingService'):PublishAsync('t', 1)",
    ),
    (
        "SubscribeAsync",
        "ServerCommunication",
        "game:GetService('MessagingService'):SubscribeAsync('t', print)",
    ),
    (
        "Teleport",
        "Teleport",
        "game:GetService('TeleportService'):Teleport(1, player)",
    ),
    (
        "TeleportAsync",
        "Teleport",
        "game:GetService('TeleportService'):TeleportAsync(1, {player})",
    ),
    (
        "TeleportPartyAsync",
        "Teleport",
        "game:GetService('TeleportService'):TeleportPartyAsync(1, {player})",
    ),
    (
        "TeleportToPlaceInstance",
        "Teleport",
        "game:GetService('TeleportService'):TeleportToPlaceInstance(1, 'a', player)",
    ),
    (
        "TeleportToPrivateServer",
        "Teleport",
        "game:GetService('TeleportService'):TeleportToPrivateServer(1, 'a', {player})",
    ),
    (
        "TeleportToSpawnByName",
        "Teleport",
        "game:GetService('TeleportService'):TeleportToSpawnByName(1, 'a', player)",
    ),
    (
        "ReserveServer",
        "Teleport",
        "game:GetService('TeleportService'):ReserveServer(1)",
    ),
    (
        "ReserveServerAsync",
        "Teleport",
        "game:GetService('TeleportService'):ReserveServerAsync(1)",
    ),
    (
        "PromptPurchase",
        "Monetization",
        "game:GetService('MarketplaceService'):PromptPurchase(player, 1)",
    ),
    (
        "PromptProductPurchase",
        "Monetization",
        "game:GetService('MarketplaceService'):PromptProductPurchase(player, 1)",
    ),
    (
        "PromptGamePassPurchase",
        "Monetization",
        "game:GetService('MarketplaceService'):PromptGamePassPurchase(player, 1)",
    ),
    (
        "PromptBundlePurchase",
        "Monetization",
        "game:GetService('MarketplaceService'):PromptBundlePurchase(player, 1)",
    ),
    (
        "PromptSubscriptionPurchase",
        "Monetization",
        "game:GetService('MarketplaceService'):PromptSubscriptionPurchase(player, 'a')",
    ),
    (
        "PromptRobuxTransferAsync",
        "Monetization",
        "game:GetService('MarketplaceService'):PromptRobuxTransferAsync(player, 2, 1)",
    ),
    (
        "BindReceiptHandler",
        "Monetization",
        "game:GetService('MarketplaceService'):BindReceiptHandler(Enum.ProductPurchaseChannel.InExperience, print)",
    ),
    (
        "PromptCommerceProductPurchase",
        "PromptExternalPurchase",
        "game:GetService('CommerceService'):PromptCommerceProductPurchase(player, 'a')",
    ),
    (
        "PromptRealWorldCommerceBrowser",
        "PromptExternalPurchase",
        "game:GetService('CommerceService'):PromptRealWorldCommerceBrowser(player, 'a')",
    ),
    ("Kick", "Consequences", "player:Kick()"),
    (
        "BanAsync",
        "Consequences",
        "Players:BanAsync({UserIds={1}, Duration=1, DisplayReason='a', PrivateReason='a'})",
    ),
    (
        "UnbanAsync",
        "Consequences",
        "Players:UnbanAsync({UserIds={1}})",
    ),
    ("require", "LoadUnownedAsset", "require(1)"),
    ("require", "LoadUnownedAsset", "require(1.5)"),
    (
        "LoadAsset",
        "LoadUnownedAsset",
        "game:GetService('InsertService'):LoadAsset(1)",
    ),
    (
        "loadAsset",
        "LoadUnownedAsset",
        "game:GetService('InsertService'):loadAsset(1)",
    ),
    (
        "LoadAssetVersion",
        "LoadUnownedAsset",
        "game:GetService('InsertService'):LoadAssetVersion(1)",
    ),
    (
        "LoadAssetAsync",
        "LoadUnownedAsset",
        "game:GetService('AssetService'):LoadAssetAsync(1)",
    ),
    ("loadstring", "LoadString", "loadstring('return 1')"),
];

const CLIENT_CALLS: &[Call] = &[
    ("GetAsync", "Network", "http:GetAsync('http://a')"),
    (
        "GetDataStore",
        "DataStore",
        "game:GetService('DataStoreService'):GetDataStore('a')",
    ),
    (
        "Teleport",
        "Teleport",
        "game:GetService('TeleportService'):Teleport(1)",
    ),
    (
        "PromptPurchase",
        "Monetization",
        "game:GetService('MarketplaceService'):PromptPurchase(player, 1)",
    ),
    ("Kick", "Consequences", "player:Kick()"),
    ("require", "LoadUnownedAsset", "require(1)"),
    (
        "LoadAsset",
        "LoadUnownedAsset",
        "game:GetService('InsertService'):LoadAsset(1)",
    ),
    ("loadstring", "LoadString", "loadstring('return 1')"),
];

fn attempts(calls: &[Call]) -> String {
    let mut code = TRY.to_owned();
    for (index, (_, _, call)) in calls.iter().enumerate() {
        code.push_str(&format!("try({index}, function() {call} end)\n"));
    }
    code
}

fn refusals(calls: &[Call]) -> Vec<String> {
    calls
        .iter()
        .enumerate()
        .map(|(index, (name, capability, _))| {
            format!("{index} false {}", refused(name, capability))
        })
        .collect()
}

fn check_refusals(rt: &Runtime, calls: &[Call]) {
    ordinary(rt, "Stores", STORES);
    sandboxed(rt, 0, &attempts(calls));
    assert_eq!(output(rt), refusals(calls));
}

#[test]
fn every_group_is_refused_on_the_server() {
    check_refusals(&new_world(false), SERVER_CALLS);
}

#[test]
fn every_group_is_refused_on_a_client() {
    let rt = new_world(true);
    let model = model(&rt, 0);
    let id = script(&rt, model, "Script", "Code", &attempts(CLIENT_CALLS));
    start(&rt, id);
    assert_eq!(output(&rt), refusals(CLIENT_CALLS));
}

#[test]
fn ordinary_scripts_behave_as_before_beside_a_sandboxed_one() {
    let run = |with_sandbox: bool, client: bool| {
        let rt = new_world(client);
        if with_sandbox {
            sandboxed(&rt, 0, "");
        }
        if !client {
            ordinary(&rt, "Stores", STORES);
        }
        let calls = if client { CLIENT_CALLS } else { SERVER_CALLS };
        let mut code = TRY.to_owned();
        code.push_str(
            r#"
            try("getfenv", function() return type(getfenv(1)), getfenv(0) == getfenv(1) end)
            try("setfenv", function()
                local function f() return x end
                setfenv(f, {x = 5})
                return f()
            end)
            try("setfenv level", function()
                local function f()
                    setfenv(1, {y = 6, setmetatable = setmetatable})
                    return y
                end
                return f()
            end)
            try("caller level", function()
                local function inner() setfenv(2, {z = 7}) end
                local function outer()
                    inner()
                    return z
                end
                return outer()
            end)
            try("bad level", function() setfenv(40, {}) end)
            task.spawn(function() print("spawned", pcall(function() return http:JSONEncode({1}) end)) end)
            "#,
        );
        for (index, (_, _, call)) in calls.iter().enumerate() {
            code.push_str(&format!(
                "task.spawn(try, {index}, function() {call} end)\n"
            ));
        }
        ordinary(&rt, "Code", &code);
        output(&rt)
    };
    for client in [false, true] {
        assert_eq!(run(true, client), run(false, client));
    }
    let out = run(true, false);
    for line in [
        "setfenv true 5",
        "setfenv level true 6",
        "caller level true 7",
    ] {
        assert!(out.contains(&line.to_owned()), "{out:#?}");
    }
    assert!(
        out.iter().any(
            |line| line.starts_with("bad level false ServerScriptService.Code:")
                && line.ends_with("invalid argument #1 to 'setfenv' (invalid level)")
        ),
        "{out:#?}"
    );
    assert!(
        !out.iter().any(|line| line.contains("lacking capability")),
        "{out:#?}"
    );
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

#[test]
fn a_granted_capability_lets_the_call_through() {
    let rt = new_world(false);
    sandboxed(
        &rt,
        NETWORK | DATA_STORE | LOAD_STRING | CONSEQUENCES,
        r#"
        local ok, err = pcall(function() return game:GetService("HttpService"):GetAsync("http://a") end)
        print(ok, string.find(err, "lacking capability", 1, true))
        print(game:GetService("DataStoreService"):GetDataStore("a").ClassName)
        print(loadstring("return 4")())
        local ok, err = pcall(function() game:GetService("Players"):UnbanAsync({UserIds={1}}) end)
        print(ok, string.find(err, "lacking capability", 1, true))
        local ok, err = pcall(require, 1)
        print(err)
        "#,
    );
    assert_eq!(
        output(&rt),
        [
            "false nil".to_owned(),
            "DataStore".to_owned(),
            "4".to_owned(),
            "false nil".to_owned(),
            refused("require", "LoadUnownedAsset"),
        ]
    );
}

#[test]
fn the_grant_is_the_intersection_of_every_sandboxed_ancestor() {
    let rt = new_world(false);
    let outer = model(&rt, NETWORK | DATA_STORE);
    let inner = make(&rt, outer, "Folder", "Inner");
    sandbox(&rt, inner, NETWORK | LOAD_STRING);
    let id = script(
        &rt,
        inner,
        "Script",
        "Code",
        r#"
        local ok, err = pcall(loadstring, "return 1")
        print(err)
        local ok, err = pcall(function() return game:GetService("DataStoreService"):GetDataStore("a") end)
        print(err)
        local ok, err = pcall(function() return game:GetService("HttpService"):GetAsync("http://a") end)
        print(string.find(err, "lacking capability", 1, true))
        "#,
    );
    capabilities(&rt, id, NETWORK | DATA_STORE | LOAD_STRING);
    start(&rt, id);
    assert_eq!(
        output(&rt),
        [
            refused("loadstring", "LoadString"),
            refused("GetDataStore", "DataStore"),
            "nil".to_owned(),
        ]
    );
}

#[test]
fn environments_are_never_reachable() {
    let rt = new_world(false);
    ordinary(
        &rt,
        "Share",
        "shared.getfenv = getfenv shared.setfenv = setfenv",
    );
    sandboxed(
        &rt,
        u64::MAX >> 1,
        r#"
        local function try(f, ...)
            print(select(2, pcall(f, ...)))
        end
        try(getfenv)
        try(getfenv, 0)
        try(getfenv, 2)
        try(setfenv, 1, {})
        try(setfenv, function() end, {})
        try(shared.getfenv, 1)
        try(shared.setfenv, 1, {})
        try(function() local t = setmetatable({}, {__index = getfenv}) return t[1] end)
        try(function() local t = setmetatable({}, {__call = getfenv}) return t() end)
        try(coroutine.wrap(getfenv))
        "#,
    );
    let get = environment_refused("getfenv");
    let set = environment_refused("setfenv");
    assert_eq!(
        output(&rt),
        [&get, &get, &get, &set, &set, &get, &set, &get, &get, &get].map(String::clone)
    );
}

const ROUTE: &str = r#"
local http = game:GetService("HttpService")
local Players = game:GetService("Players")
local player = Players.Bob
"#;

#[track_caller]
fn route_is_refused(name: &str, capability: &str, code: &str) {
    let rt = new_world(false);
    sandboxed(&rt, 0, &format!("{ROUTE}{code}"));
    let out = output(&rt);
    let expected = refused(name, capability);
    assert!(
        out.iter().any(|line| line.contains(&expected)),
        "{code}\n{out:#?}"
    );
    assert!(
        !out.iter().any(|line| line.contains("REACHED")),
        "{code}\n{out:#?}"
    );
}

#[test]
fn calls_without_a_script_frame_are_refused() {
    for code in [
        "task.spawn(http.GetAsync, http, 'u')",
        "task.defer(http.GetAsync, http, 'u')",
        "task.delay(0, http.GetAsync, http, 'u')",
        "print(pcall(http.GetAsync, http, 'u'))",
        "print(xpcall(http.GetAsync, function(e) return e end, http, 'u'))",
        "print(pcall(pcall, http.GetAsync, http, 'u'))",
        "print(select(2, pcall(pcall, http.GetAsync, http, 'u')))",
        "coroutine.wrap(http.GetAsync)(http, 'u')",
        "print(coroutine.resume(coroutine.create(http.GetAsync), http, 'u'))",
        "print(coroutine.resume(coroutine.create(pcall), http.GetAsync, http, 'u')) print(select(3, coroutine.resume(coroutine.create(pcall), http.GetAsync, http, 'u')))",
        "task.spawn(coroutine.create(http.GetAsync), http, 'u')",
        "task.spawn(task.spawn, http.GetAsync, http, 'u')",
        "task.spawn(pcall, function(...) print(pcall(...)) end, http.GetAsync, http, 'u')",
        "coroutine.wrap(task.spawn)(http.GetAsync, http, 'u')",
        "task.spawn(coroutine.wrap(task.spawn), http.GetAsync, http, 'u')",
        "local e = Instance.new('BindableEvent') e.Event:Connect(task.spawn) e:Fire(http.GetAsync, http, 'u')",
        "local e = Instance.new('BindableEvent') e.Event:Connect(http.GetAsync) e:Fire(http, 'u')",
        "local f = Instance.new('BindableFunction') f.OnInvoke = http.GetAsync print(pcall(f.Invoke, f, http, 'u'))",
    ] {
        route_is_refused("GetAsync", "Network", code);
    }
}

#[test]
fn a_kick_connected_to_an_event_is_refused() {
    for code in [
        "local e = Instance.new('BindableEvent') e.Event:Connect(player.Kick) e:Fire(player)",
        "local e = Instance.new('BindableEvent') e.Event:Once(player.Kick) e:Fire(player)",
        "workspace.ChildAdded:Connect(function() end) task.defer(player.Kick, player)",
        "task.spawn(player.Kick, player)",
    ] {
        route_is_refused("Kick", "Consequences", code);
    }
}

#[test]
fn an_ordinary_script_keeps_passing_engine_methods_to_task() {
    let rt = new_world(false);
    sandboxed(&rt, 0, "");
    ordinary(
        &rt,
        "Save",
        r#"
        local store = game:GetService("DataStoreService"):GetDataStore("a")
        task.spawn(store.SetAsync, store, "k", 1)
        task.defer(store.SetAsync, store, "d", 2)
        task.delay(0, store.SetAsync, store, "l", 3)
        task.spawn(pcall, store.SetAsync, store, "p", 4)
        task.spawn(task.spawn, store.SetAsync, store, "n", 5)
        task.wait(0.05)
        for _, key in {"k", "d", "l", "p", "n"} do
            print((store:GetAsync(key)))
        end
        "#,
    );
    assert_eq!(finish(&rt, 20), ["1", "2", "3", "4", "5"]);
}

#[test]
fn a_sandboxed_module_stays_refused_when_ordinary_code_calls_it() {
    let rt = new_world(false);
    let model = model(&rt, 0);
    script(
        &rt,
        model,
        "ModuleScript",
        "Lib",
        r#"
        local http = game:GetService("HttpService")
        return function()
            print(pcall(function() return http:GetAsync("u") end))
            task.spawn(http.GetAsync, http, "u")
            task.defer(http.GetAsync, http, "u")
        end
        "#,
    );
    ordinary(&rt, "Run", "require(workspace.Free.Lib)()");
    let out = output(&rt);
    let expected = refused("GetAsync", "Network");
    assert_eq!(out.len(), 3, "{out:#?}");
    assert!(out.iter().all(|line| line.contains(&expected)), "{out:#?}");
}

#[test]
fn a_module_outside_the_sandbox_keeps_its_own_identity() {
    let rt = new_world(false);
    let storage = service(&rt, "ReplicatedStorage");
    script(
        &rt,
        storage,
        "ModuleScript",
        "Game",
        r#"return function() print(game:GetService("DataStoreService"):GetDataStore("a").ClassName) end"#,
    );
    sandboxed(&rt, 0, "require(game.ReplicatedStorage.Game)()");
    assert_eq!(output(&rt), ["DataStore"]);
}

const LIB: &str = r#"
return function()
    return select(2, pcall(function() return game:GetService("HttpService"):GetAsync("u") end))
end
"#;

#[test]
fn a_module_cannot_leave_the_sandbox_before_it_is_required() {
    for code in [
        "local m = script.Parent.Lib:Clone() print(require(m)())",
        "local m = script.Parent.Lib:Clone() m.Parent = game.ReplicatedStorage print(require(m)())",
        "local m = script.Parent.Lib m.Parent = game.ReplicatedStorage print(require(m)())",
        "local m = script.Parent.Lib m.Parent = nil print(require(m)())",
        "local m = script.Parent.Lib:Clone() m.Name = '[rook] x' print(require(m)())",
        "local m = script.Parent.Holder:Clone() print(require(m.Inner)())",
        "local m = script.Parent.Holder.Inner script.Parent.Holder.Parent = game.ReplicatedStorage print(require(m)())",
        "local m = script.Parent.Lib script.Parent:Destroy() print(require(m)())",
        "local m = script.Parent.Holder.Inner script.Parent:ClearAllChildren() print(require(m)())",
        "local m = script.Parent.Lib m.Parent = workspace m:Destroy() print(require(m)())",
        "local m = script.Parent.Lib:clone() print(require(m)())",
        "local c = script.Parent:Clone() c.Sandbox = nil print(require(c.Lib)())",
    ] {
        let rt = new_world(false);
        let model = model(&rt, 0);
        script(&rt, model, "ModuleScript", "Lib", LIB);
        let holder = make(&rt, model, "Folder", "Holder");
        script(&rt, holder, "ModuleScript", "Inner", LIB);
        let id = script(&rt, model, "Script", "Code", code);
        start(&rt, id);
        let out = output(&rt);
        if code.contains("Sandbox = nil") {
            assert!(
                !out.iter().any(|line| line.contains("HttpService")),
                "{code}\n{out:#?}"
            );
            continue;
        }
        let expected = refused("GetAsync", "Network");
        assert!(
            out.iter().any(|line| line.contains(&expected)),
            "{code}\n{out:#?}"
        );
    }
}

const REPORT: &str = r#"
local ok, err = pcall(function() return game:GetService("HttpService"):GetAsync("u") end)
print("ran", script:GetFullName(), err)
"#;

#[test]
fn a_script_cannot_leave_the_sandbox_by_moving() {
    for code in [
        "local s = script.Parent.Other:Clone() s.Disabled = false s.Parent = game.ServerScriptService",
        "local s = script.Parent.Other s.Parent = game.ServerScriptService s.Disabled = false",
        "local s = script.Parent.Other s.Parent = nil s.Disabled = false s.Parent = workspace",
        "local f = script.Parent.Folder:Clone() f.Other.Disabled = false f.Parent = workspace",
        "local f = script.Parent.Folder f.Parent = workspace f.Other.Disabled = false",
    ] {
        let rt = new_world(false);
        let model = model(&rt, 0);
        let folder = make(&rt, model, "Folder", "Folder");
        for parent in [model, folder] {
            let other = script(&rt, parent, "Script", "Other", REPORT);
            rt.world_mut()
                .dom
                .set_property_by_name(other, "Disabled", Value::Bool(true))
                .unwrap();
        }
        let id = script(&rt, model, "Script", "Code", code);
        start(&rt, id);
        let out = output(&rt);
        let expected = refused("GetAsync", "Network");
        assert!(
            out.len() == 1 && out[0].contains(&expected),
            "{code}\n{out:#?}"
        );
    }
}

#[test]
fn a_restarted_script_stays_refused() {
    let rt = new_world(false);
    let model = model(&rt, 0);
    let id = script(
        &rt,
        model,
        "Script",
        "Code",
        r#"
        local ok, err = pcall(function() return game:GetService("HttpService"):GetAsync("u") end)
        print(script:GetFullName(), err)
        if script.Parent ~= game.ServerScriptService then
            task.defer(function()
                script.Parent = nil
                script.Parent = game.ServerScriptService
            end)
        end
        "#,
    );
    start(&rt, id);
    let out = output(&rt);
    let expected = refused("GetAsync", "Network");
    assert_eq!(out.len(), 2, "{out:#?}");
    assert!(out.iter().all(|line| line.contains(&expected)), "{out:#?}");
}

#[test]
fn an_ordinary_change_after_the_start_does_not_widen_the_grant() {
    let rt = new_world(false);
    sandboxed(
        &rt,
        0,
        r#"
        task.wait(0.05)
        print(select(2, pcall(function() return game:GetService("HttpService"):GetAsync("u") end)))
        "#,
    );
    ordinary(
        &rt,
        "Open",
        "workspace.Free.Sandboxed = false workspace.Free.Code.Sandboxed = false",
    );
    assert_eq!(finish(&rt, 20), [refused("GetAsync", "Network")]);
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

#[test]
fn capability_control_lets_a_script_write_them() {
    let rt = new_world(false);
    sandboxed(
        &rt,
        CONTROL,
        r#"script.Parent.Sandboxed = false print(script.Parent.Sandboxed)"#,
    );
    assert_eq!(output(&rt), ["false"]);
}

#[test]
fn a_loaded_chunk_keeps_its_callers_grant() {
    let rt = new_world(false);
    sandboxed(
        &rt,
        LOAD_STRING,
        r#"
        local chunk = loadstring("return select(2, pcall(function() return game:GetService('HttpService'):GetAsync('u') end))")
        print(chunk())
        local direct = loadstring("local h = game:GetService('HttpService') return h:GetAsync('u')")
        print(select(2, pcall(direct)))
        task.spawn(direct)
        task.spawn(loadstring("task.spawn(game:GetService('HttpService').GetAsync, game:GetService('HttpService'), 'u')"))
        "#,
    );
    let out = output(&rt);
    let expected = refused("GetAsync", "Network");
    assert_eq!(out.len(), 4, "{out:#?}");
    assert!(out.iter().all(|line| line.contains(&expected)), "{out:#?}");
}

#[test]
fn a_chunk_loaded_without_a_script_frame_keeps_the_grant() {
    let rt = new_world(false);
    let storage = service(&rt, "ReplicatedStorage");
    script(
        &rt,
        storage,
        "ModuleScript",
        "Game",
        "return function(callback) return callback() end",
    );
    sandboxed(
        &rt,
        LOAD_STRING,
        r#"
        local thread = task.delay(100, loadstring, "return game:GetService('HttpService'):GetAsync('u')")
        local _, chunk = coroutine.resume(thread, "return game:GetService('HttpService'):GetAsync('u')")
        print(select(2, pcall(require(game.ReplicatedStorage.Game), chunk)))
        "#,
    );
    let out = output(&rt);
    let expected = refused("GetAsync", "Network");
    assert_eq!(out.len(), 1, "{out:#?}");
    assert!(out[0].contains(&expected), "{out:#?}");
}

#[test]
fn a_receipt_handler_cannot_be_replaced() {
    let rt = new_world(false);
    sandboxed(
        &rt,
        0,
        r#"print(select(2, pcall(function() game:GetService("MarketplaceService").ProcessReceipt = print end)))"#,
    );
    assert_eq!(
        output(&rt),
        ["The current thread cannot write 'ProcessReceipt' (lacking capability Monetization)"]
    );
}

#[test]
fn a_gui_cloned_into_player_gui_stays_refused_and_runs() {
    let rt = new_world(true);
    let model = model(&rt, 0);
    let screen = make(&rt, model, "ScreenGui", "Screen");
    script(
        &rt,
        screen,
        "LocalScript",
        "Local",
        r#"
        local ok, err = pcall(function() game:GetService("Players").LocalPlayer:Kick() end)
        print("ran", script:GetFullName(), err)
        "#,
    );
    let id = script(
        &rt,
        model,
        "Script",
        "Code",
        r#"
        local gui = game:GetService("Players").LocalPlayer.PlayerGui
        script.Parent.Screen:Clone().Parent = gui
        "#,
    );
    rt.world_mut()
        .dom
        .set_property_by_name(id, "RunContext", Value::Enum(2))
        .unwrap();
    start(&rt, id);
    assert_eq!(
        output(&rt),
        [format!(
            "ran Players.Bob.PlayerGui.Screen.Local {}",
            refused("Kick", "Consequences")
        )]
    );
}

#[test]
fn engine_copies_of_sandboxed_code_stay_marked() {
    let rt = new_world(false);
    let mut w = rt.world_mut();
    let workspace = w.dom.find_service("Workspace").unwrap();
    let model = w.dom.create_by_name("Model").unwrap();
    w.dom.set_parent(model, Some(workspace)).unwrap();
    w.dom
        .set_property_by_name(model, "Sandboxed", Value::Bool(true))
        .unwrap();
    let tool = w.dom.create_by_name("Tool").unwrap();
    w.dom.set_parent(tool, Some(model)).unwrap();
    let part = w.dom.create_by_name("Part").unwrap();
    w.dom.set_parent(part, Some(model)).unwrap();
    let code = w.dom.create_by_name("Script").unwrap();
    w.dom.set_parent(code, Some(tool)).unwrap();
    let copy = w.dom.copy_instance(tool);
    assert_eq!(w.dom.bool_property(copy, "Sandboxed"), Some(true));
    let plain = w.dom.copy_instance(part);
    assert_eq!(w.dom.bool_property(plain, "Sandboxed"), Some(false));
    w.dom.set_parent(part, Some(workspace)).unwrap();
    assert_eq!(w.dom.bool_property(part, "Sandboxed"), Some(false));
}

#[test]
fn a_module_is_judged_when_first_required() {
    let rt = new_world(false);
    let storage = service(&rt, "ReplicatedStorage");
    let lib = script(&rt, storage, "ModuleScript", "Lib", LIB);
    sandbox(&rt, lib, LOAD_ASSET);
    ordinary(&rt, "Run", "print(require(game.ReplicatedStorage.Lib)())");
    let out = output(&rt);
    let expected = refused("GetAsync", "Network");
    assert!(out.iter().all(|line| line.contains(&expected)), "{out:#?}");
    assert_eq!(out.len(), 1);
}
