use crate::tests::*;

/// The three members existed only as unimplemented fallbacks before this
/// slice; each call used to report "is not implemented in Rook yet".
#[test]
fn collection_service_collections_exist() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local created = cs:CreateCollection("Part")
        print(typeof(created), created.Query, created.Root == workspace, created.Enabled)
        local all = cs:GetCollections(workspace)
        print(typeof(all), #all)
        local legacy = cs:GetCollection("Configuration")
        print(typeof(legacy), #legacy)
        "#,
        0,
        &["Collection Part true true", "table 0", "table 0"],
    );
}

/// Two collections can cover the same instance; retrieval, duplicate
/// registration, removal, property and count reads stay in step.
#[test]
fn two_collections_retrieve_members_and_remove_them() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local folder = Instance.new("Folder")
        folder.Name = "Arena"
        folder.Parent = workspace
        local part = Instance.new("Part")
        part.Name = "Brick"
        part.Parent = folder

        local parts = cs:CreateCollection("Part")
        local tagged = cs:CreateCollection("BasePart.Lava")
        local events = {}
        function parts.OnAdded(instance)
            table.insert(events, "add1:" .. instance.Name)
        end
        function parts.OnRemoved(instance)
            table.insert(events, "remove1:" .. instance.Name)
        end
        function tagged.OnAdded(instance)
            table.insert(events, "add2:" .. instance.Name)
        end
        function tagged.OnRemoved(instance)
            table.insert(events, "remove2:" .. instance.Name)
        end

        print("counts", parts:GetCount(), tagged:GetCount())
        print("events", table.concat(events, ","))
        cs:AddTag(part, "Lava")
        cs:AddTag(part, "Lava")
        print("tagged count", tagged:GetCount(), #cs:GetCollections(part))
        print("event count", #events)

        local members = {}
        tagged:ForEach(function(instance)
            table.insert(members, instance.Name)
            instance:AddTag("Inside")
        end)
        print("foreach", table.concat(members, ","), #cs:GetTagged("Inside"))

        local reverse = cs:GetCollections(part)
        print("reverse", #reverse, reverse[1] == parts, reverse[2] == tagged)
        local other = cs:GetCollections(workspace)
        print("outside", #other)
        cs:RemoveTag(part, "Lava")
        print("removed", tagged:GetCount(), #cs:GetCollections(part))
        print("events2", table.concat(events, ","))

        part:Destroy()
        print("destroyed", parts:GetCount(), tagged:GetCount())
        print("events3", table.concat(events, ","))
        "#,
        0,
        &[
            "counts 1 0",
            "events add1:Brick",
            "tagged count 1 2",
            "event count 2",
            "foreach Brick 1",
            "reverse 2 true true",
            "outside 0",
            "removed 0 1",
            "events2 add1:Brick,add2:Brick,remove2:Brick",
            "destroyed 0 0",
            "events3 add1:Brick,add2:Brick,remove2:Brick,remove1:Brick",
        ],
    );
}

/// Existing matches fire `OnAdded` when it is first assigned; disabling
/// removes all members and re-enabling re-evaluates the query.
#[test]
fn enabling_removing_and_initial_callbacks() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local part = Instance.new("Part")
        part.Parent = workspace
        local col = cs:CreateCollection("Part")
        local log = {}
        function col.OnAdded(instance) table.insert(log, "added:" .. instance.Name) end
        function col.OnRemoved(instance) table.insert(log, "removed:" .. instance.Name) end
        print("initial", col:GetCount(), table.concat(log, ","))
        col.Enabled = false
        print("off", col.Enabled, col:GetCount(), table.concat(log, ","))
        print("off reverse", #cs:GetCollections(part))
        col.Enabled = true
        print("on", col.Enabled, col:GetCount(), table.concat(log, ","))
        col:Destroy()
        print("destroyed", col:GetCount(), #cs:GetCollections(part))
        print("destroyed log", table.concat(log, ","))
        local ok, err = pcall(function() col:ForEach(function() end) end)
        print("foreach destroyed", ok, err)
        col:Destroy()
        "#,
        0,
        &[
            "initial 1 added:Part",
            "off false 0 added:Part,removed:Part",
            "off reverse 0",
            "on true 1 added:Part,removed:Part,added:Part",
            "destroyed 0 0",
            "destroyed log added:Part,removed:Part,added:Part,removed:Part",
            "foreach destroyed false Cannot call ForEach on a destroyed Collection",
        ],
    );
}

/// Argument, selector, callback and read-only property failures all raise.
#[test]
fn collection_errors_and_restrictions() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local function report(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        report("create missing", function() return cs:CreateCollection() end)
        report("create bad type", function() return cs:CreateCollection({}) end)
        report("create selector", function() return cs:CreateCollection("Part >") end)
        report("create root", function() return cs:CreateCollection("Part", 5) end)
        report("getcollections missing", function() return cs:GetCollections() end)
        report("getcollections bad", function() return cs:GetCollections("Part") end)
        print("getcollections nil", #cs:GetCollections(nil))
        report("getcollection missing", function() return cs:GetCollection() end)
        report("getcollection bad", function() return cs:GetCollection({}) end)
        local col = cs:CreateCollection("Part")
        report("query write", function() col.Query = "Model" end)
        report("root write", function() col.Root = workspace end)
        report("enabled type", function() col.Enabled = "yes" end)
        report("callback type", function() col.OnAdded = 1 end)
        report("callback name", function() col.OnTuched = function() end end)
        report("property callback", function() col.OnPropertyChanged.Nope = function() end end)
        col.OnAdded = function() end
        report("duplicate callback", function() col.OnAdded = function() end end)
        report("reassign same namespace", function() col.OnAdded = function() end end)
        "#,
        0,
        &[
            "create missing false Argument 1 missing or nil",
            "create bad type false invalid argument #1 to 'CreateCollection' (string expected, got table)",
            "create selector false Invalid selector: expected selector",
            "create root false Unable to cast value to Object",
            "getcollections missing false Argument 1 missing or nil",
            "getcollections bad false Unable to cast value to Object",
            "getcollections nil 0",
            "getcollection missing false Argument 1 missing or nil",
            "getcollection bad false invalid argument #1 to 'GetCollection' (string expected, got table)",
            "query write false Query member of Collection is read-only and cannot be assigned to",
            "root write false Root member of Collection is read-only and cannot be assigned to",
            "enabled type false Unable to cast string to bool",
            "callback type false Unable to cast number to function",
            "callback name false OnTuched is not a valid callback name on Collection",
            "property callback false OnPropertyChanged.Nope is not a valid property callback on Collection",
            "duplicate callback false Callback OnAdded is already assigned",
            "reassign same namespace false Callback OnAdded is already assigned",
        ],
    );
}

/// The legacy `GetCollection` finds only the five supported classes in the
/// DataModel, including nested ones.
#[test]
fn legacy_get_collection_finds_supported_classes() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local a = Instance.new("Configuration")
        a.Name = "One"
        a.Parent = workspace
        local folder = Instance.new("Folder")
        folder.Parent = workspace
        local b = Instance.new("Configuration")
        b.Name = "Two"
        b.Parent = folder
        Instance.new("VehicleSeat").Parent = workspace
        Instance.new("Part").Parent = workspace
        local configs = cs:GetCollection("Configuration")
        print(#configs, configs[1] == a, configs[2] == b)
        print(#cs:GetCollection("VehicleSeat"), #cs:GetCollection("Part"))
        "#,
        0,
        &["2 true true", "1 0"],
    );
}

/// Property, attribute and event callbacks run only for members, and
/// RunService callbacks receive every member and the frame delta.
#[test]
fn collection_callbacks_observe_changes_and_events() {
    let out = run(
        r#"
        local cs = game:GetService("CollectionService")
        game:GetService("RunService")
        local part = Instance.new("Part")
        part.Name = "Target"
        part.Parent = workspace
        local loose = Instance.new("Part")
        loose.Name = "Loose"
        loose.Parent = workspace
        local col = cs:CreateCollection("Part#Target")
        function col.OnPropertyChanged.Color(instance)
            print("color", instance.Name)
        end
        function col.OnAttributeChanged.Heat(instance)
            print("heat", instance.Name)
        end
        function col.OnHeartbeat(instance, dt)
            print("beat", instance.Name, dt)
        end
        part.Color = Color3.fromRGB(255, 0, 0)
        loose.Color = Color3.fromRGB(0, 255, 0)
        part:SetAttribute("Heat", 5)
        loose:SetAttribute("Heat", 5)
        "#,
        1,
    );
    assert_eq!(
        out,
        [
            "color Target",
            "heat Target",
            "beat Target 0.016666666666666666",
        ]
    );
}

/// A collection's query with an explicit root only tracks descendants of
/// that root, including when the root is not in the DataModel.
#[test]
fn explicit_root_scopes_membership() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local folder = Instance.new("Folder")
        folder.Parent = workspace
        local inside = Instance.new("Part")
        inside.Name = "Inside"
        inside.Parent = folder
        local outside = Instance.new("Part")
        outside.Name = "Outside"
        outside.Parent = workspace
        local col = cs:CreateCollection("Part", folder)
        print(col.Root == folder, col:GetCount())
        local names = {}
        col:ForEach(function(instance) table.insert(names, instance.Name) end)
        print(table.concat(names, ","))
        print(#cs:GetCollections(inside), #cs:GetCollections(outside))
        folder:Destroy()
        print("after root destroy", col:GetCount(), #cs:GetCollections(inside))
        "#,
        0,
        &["true 1", "Inside", "1 0", "after root destroy 0 0"],
    );
}

/// Every DataModel owns its own collections: two runtimes with separate
/// games do not share handles, counts or reverse lookups.
#[test]
fn collections_are_isolated_between_game_sessions() {
    let run_session = |query: &str| -> Vec<String> {
        let source = format!(
            r#"
            local cs = game:GetService("CollectionService")
            local part = Instance.new("Part")
            part.Parent = workspace
            local col = cs:CreateCollection("{query}")
            print(col.Query, col:GetCount(), #cs:GetCollections(part))
            col:Destroy()
            print(col:GetCount(), #cs:GetCollections(part))
            "#
        );
        run(&source, 0)
    };
    assert_eq!(run_session("Part"), ["Part 1 1", "0 0"], "first session");
    assert_eq!(run_session("Model"), ["Model 0 0", "0 0"], "second session");
}
