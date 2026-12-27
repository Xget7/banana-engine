use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rbx_types::SecurityCapabilities;
use rook_dom::{Dom, InstanceId};
use rook_types::Value;

const NETWORK: u64 = 1 << 23;

const DATA_STORE: u64 = 1 << 22;

const LOAD_STRING: u64 = 1 << 17;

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
    let rt = crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
