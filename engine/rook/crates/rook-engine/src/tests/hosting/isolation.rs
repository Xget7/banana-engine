use super::*;

const WRITE: &str = r#"
    _G.secret = "g"
    shared.secret = "s"
    local function service(name) return game:GetService(name) end
    service("DataStoreService"):GetDataStore("S"):SetAsync("k", "data")
    service("DataStoreService"):GetGlobalDataStore():SetAsync("k", "global")
    service("DataStoreService"):GetOrderedDataStore("S"):SetAsync("k", 5)
    service("MemoryStoreService"):GetSortedMap("S"):SetAsync("k", "map", 60)
    service("MemoryStoreService"):GetHashMap("S"):SetAsync("k", "hash", 60)
    service("SharedTableRegistry"):SetSharedTable("S", SharedTable.new({ k = "table" }))
    service("CollectionService"):AddTag(workspace, "secret")
    workspace:SetAttribute("secret", "attribute")
    local part = Instance.new("Part")
    part.Name = "Secret"
    part.Parent = workspace
    local module = Instance.new("ModuleScript")
    module.Name = "Module"
    module.Parent = service("ServerStorage")
    service("MessagingService"):PublishAsync("topic", "message")
    service("PhysicsService"):RegisterCollisionGroup("Secret")
    service("LocalizationService"):SetAttribute("secret", "service")
    print("isolation-marker server")
"#;

const CLIENT_WRITE: &str = r#"
    _G.client = "g"
    shared.client = "s"
    workspace:SetAttribute("client", "attribute")
    print("isolation-marker client")
"#;

const CLIENT_READ: &str = r#"
    local found = {
        global = _G.client,
        shared = shared.client,
        attribute = workspace:GetAttribute("client"),
        part = workspace:FindFirstChild("Secret"),
    }
    for _, entry in game:GetService("LogService"):GetLogHistory() do
        if string.find(entry.message, "isolation-marker", 1, true) then found.history = true end
    end
    local names = {}
    for name in found do table.insert(names, name) end
    table.sort(names)
    print("found", table.concat(names, " "))
"#;

const LISTEN: &str = r#"
    heard = {}
    game:GetService("MessagingService"):SubscribeAsync("topic", function(message)
        table.insert(heard, "message " .. message.Data)
    end)
    game:GetService("CollectionService"):GetInstanceAddedSignal("secret"):Connect(function()
        table.insert(heard, "tag")
    end)
    workspace.ChildAdded:Connect(function(child)
        if child.Name == "Secret" then table.insert(heard, "child") end
    end)
    workspace:GetAttributeChangedSignal("secret"):Connect(function()
        table.insert(heard, "attribute")
    end)
    _G.heard = function() return heard end
"#;

const READ: &str = r#"
    local function service(name) return game:GetService(name) end
    local shared_table = service("SharedTableRegistry"):GetSharedTable("S")
    local found = {
        global = _G.secret,
        shared = shared.secret,
        data = (service("DataStoreService"):GetDataStore("S"):GetAsync("k")),
        everyone = (service("DataStoreService"):GetGlobalDataStore():GetAsync("k")),
        ordered = (service("DataStoreService"):GetOrderedDataStore("S"):GetAsync("k")),
        map = (service("MemoryStoreService"):GetSortedMap("S"):GetAsync("k")),
        hash = service("MemoryStoreService"):GetHashMap("S"):GetAsync("k"),
        shared_table = shared_table and shared_table.k,
        tagged = service("CollectionService"):GetTagged("secret")[1],
        attribute = workspace:GetAttribute("secret"),
        part = workspace:FindFirstChild("Secret"),
        group = service("PhysicsService"):IsCollisionGroupRegistered("Secret") or nil,
        service = service("LocalizationService"):GetAttribute("secret"),
    }
    for _, entry in service("LogService"):GetLogHistory() do
        if string.find(entry.message, "isolation-marker", 1, true) then found.history = true end
    end
    local names = {}
    for name in found do table.insert(names, name) end
    table.sort(names)
    print("found", table.concat(names, " "))
    local heard = _G.heard()
    table.sort(heard)
    print("heard", table.concat(heard, " "))
"#;

fn fresh(options: &Options) -> Session {
    let mut server = Server::new(options).unwrap();
    use_r6(&server);
    server.start();
    let mut session = Session::new(server, options.clone());
    session.join("A", 1).unwrap();
    session.server().run_extra_script(LISTEN).unwrap();
    session.run_for(0.1);
    said(&session);
    session
}

fn client(session: &Session) -> &DataModel {
    session.client(0).unwrap()
}

fn said(session: &Session) -> [Vec<String>; 2] {
    let client = client(session).take_log();
    [
        lines(session.server()),
        client.into_iter().map(|e| e.message).collect(),
    ]
}

fn seen(session: &Session) -> [Vec<String>; 2] {
    session.server().run_extra_script(READ).unwrap();
    client(session).run_extra_script(CLIENT_READ).unwrap();
    said(session)
}

fn marked(said: [Vec<String>; 2]) -> [Vec<String>; 2] {
    said.map(|lines| {
        (lines.into_iter())
            .filter(|line| line.contains("isolation-marker"))
            .collect()
    })
}

#[test]
fn two_sessions_in_one_process_share_nothing() {
    let nothing = [
        vec!["found ".to_string(), "heard ".to_string()],
        vec!["found ".to_string()],
    ];
    let mut writer = fresh(&Options::default());
    let mut other = fresh(&Options::default());
    writer.server().run_extra_script(WRITE).unwrap();
    client(&writer).run_extra_script(CLIENT_WRITE).unwrap();
    writer.run_for(0.2);
    other.run_for(0.2);
    assert_eq!(marked(said(&other)), [const { Vec::<String>::new() }; 2]);
    assert_eq!(
        marked(said(&writer)),
        [["isolation-marker server"], ["isolation-marker client"]]
    );
    assert_eq!(seen(&other), nothing);
    assert_eq!(
        seen(&writer),
        [
            vec![
                "found attribute data everyone global group hash history map ordered part service shared shared_table tagged",
                "heard attribute child message message tag",
            ],
            vec!["found attribute global history part shared"],
        ]
    );
    let mut later = fresh(&Options::default());
    later.run_for(0.2);
    assert_eq!(seen(&later), nothing);
}
