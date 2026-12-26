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
        &["CollectionHandle Part true true", "table 0", "table 0"],
    );
}

/// Two collections can cover the same instance; retrieval, duplicate
/// registration, removal, property and count reads stay in step.
#[test]
fn two_collections_retrieve_members_and_remove_them() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local function settle() task.wait() task.wait() end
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

        settle()
        print("counts", parts:GetCount(), tagged:GetCount())
        print("events", table.concat(events, ","))
        cs:AddTag(part, "Lava")
        cs:AddTag(part, "Lava")
        print("tagged at once", tagged:GetCount(), #cs:GetCollections(part))
        settle()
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
        print("removed at once", tagged:GetCount(), #cs:GetCollections(part))
        settle()
        print("removed", tagged:GetCount(), #cs:GetCollections(part))
        print("events2", table.concat(events, ","))

        part:Destroy()
        settle()
        print("destroyed", parts:GetCount(), tagged:GetCount())
        print("events3", table.concat(events, ","))
        "#,
        10,
        &[
            "counts 1 0",
            "events add1:Brick",
            "tagged at once 0 2",
            "tagged count 1 2",
            "event count 2",
            "foreach Brick 1",
            "reverse 2 true true",
            "outside 0",
            "removed at once 0 1",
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
        local function settle() task.wait() task.wait() end
        local part = Instance.new("Part")
        part.Parent = workspace
        local col = cs:CreateCollection("Part")
        local log = {}
        function col.OnAdded(instance) table.insert(log, "added:" .. instance.Name) end
        function col.OnRemoved(instance) table.insert(log, "removed:" .. instance.Name) end
        print("at once", col:GetCount(), #log)
        settle()
        print("initial", col:GetCount(), table.concat(log, ","))
        col.Enabled = false
        settle()
        print("off", col.Enabled, col:GetCount(), table.concat(log, ","))
        print("off reverse", #cs:GetCollections(part))
        col.Enabled = true
        settle()
        print("on", col.Enabled, col:GetCount(), table.concat(log, ","))
        col:Destroy()
        settle()
        print("destroyed", pcall(function() return col:GetCount() end))
        print("destroyed reverse", #cs:GetCollections(part))
        print("destroyed log", table.concat(log, ","))
        local ok, err = pcall(function() col:ForEach(function() end) end)
        print("foreach destroyed", ok, err)
        col:Destroy()
        "#,
        10,
        &[
            "at once 1 0",
            "initial 1 added:Part",
            "off false 0 added:Part,removed:Part",
            "off reverse 0",
            "on true 1 added:Part,removed:Part,added:Part",
            "destroyed false Collection does not exist",
            "destroyed reverse 0",
            "destroyed log added:Part,removed:Part,added:Part,removed:Part",
            "foreach destroyed false Collection does not exist",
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
        report("getcollection bad", function() return #cs:GetCollection({}) end)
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
            "create bad type false Invalid selector: expected class name",
            "create selector false Invalid selector: expected selector",
            "create root false Unable to cast value to Object",
            "getcollections missing false Argument 1 missing or nil",
            "getcollections bad false Unable to cast value to Object",
            "getcollections nil 0",
            "getcollection missing false Argument 1 missing or nil",
            "getcollection bad true 0",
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
            print(#cs:GetCollections(part))
            "#
        );
        run(&source, 0)
    };
    assert_eq!(run_session("Part"), ["Part 1 1", "0"], "first session");
    assert_eq!(run_session("Model"), ["Model 0 0", "0"], "second session");
}

/// Name and tag branches overlap on one instance. Snapshots settle two
/// frames first so deferred callbacks are observed without assuming they
/// run immediately.
#[test]
fn overlapping_name_and_tag_branches_keep_one_member_until_all_stop_matching() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local root = Instance.new("Folder")
        root.Name = "Root"
        root.Parent = workspace
        local part = Instance.new("Part")
        part.Name = "Lamp"
        part.Parent = root
        cs:AddTag(part, "Light")
        local col = cs:CreateCollection("Part#Lamp, .Light", root)
        local events = {}
        function col.OnAdded(instance) table.insert(events, "add:" .. instance.Name) end
        function col.OnRemoved(instance) table.insert(events, "remove:" .. instance.Name) end
        local function settle()
            task.wait()
            task.wait()
        end
        local function snapshot(label)
            local names = {}
            local reverse = cs:GetCollections(part)
            col:ForEach(function(instance) table.insert(names, instance.Name) end)
            print(label, col:GetCount(), table.concat(names, ","), #reverse, reverse[1] == col, table.concat(events, ","))
        end
        settle()
        snapshot("overlap")
        part.Name = "Glow"
        settle()
        snapshot("tag-only")
        cs:RemoveTag(part, "Light")
        settle()
        snapshot("none")
        cs:AddTag(part, "Light")
        settle()
        snapshot("tag-back")
        part.Name = "Lamp"
        settle()
        snapshot("overlap-back")
        cs:RemoveTag(part, "Light")
        settle()
        snapshot("name-only")
        part:Destroy()
        settle()
        snapshot("destroyed")
        print("last", col:GetCount(), #cs:GetCollections(part), table.concat(events, ","))
        col:Destroy()
        root:Destroy()
        "#,
        14,
        &[
            "overlap 1 Lamp 1 true add:Lamp",
            "tag-only 1 Glow 1 true add:Lamp",
            "none 0  0 false add:Lamp,remove:Glow",
            "tag-back 1 Glow 1 true add:Lamp,remove:Glow,add:Glow",
            "overlap-back 1 Lamp 1 true add:Lamp,remove:Glow,add:Glow",
            "name-only 1 Lamp 1 true add:Lamp,remove:Glow,add:Glow",
            "destroyed 0  0 false add:Lamp,remove:Glow,add:Glow,remove:Lamp",
            "last 0 0 add:Lamp,remove:Glow,add:Glow,remove:Lamp",
        ],
    );
}

#[test]
fn in_root_reparent_keeps_direct_child_membership_and_duplicate_query_has_independent_callbacks() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local function settle() task.wait() task.wait() end
        local root = Instance.new("Folder")
        root.Name = "Root"
        root.Parent = workspace
        local outside = Instance.new("Folder")
        outside.Name = "Outside"
        outside.Parent = root

        local into = Instance.new("Folder")
        into.Name = "Into"
        into.Parent = root
        local intoModel = Instance.new("Model")
        intoModel.Name = "Deck"
        intoModel.Parent = into
        local intoPart = Instance.new("Part")
        intoPart.Name = "Lamp"
        intoPart.Parent = into
        local intoDirect = cs:CreateCollection("> Part", into)
        local intoNamed = cs:CreateCollection("Part#Lamp", into)
        local intoAdded, intoRemoved = {}, {}
        function intoDirect.OnAdded(inst) table.insert(intoAdded, inst.Name) end
        function intoDirect.OnRemoved(inst) table.insert(intoRemoved, inst.Name) end
        local function names(col)
            local list = {}
            col:ForEach(function(inst) table.insert(list, inst.Name) end)
            table.sort(list)
            return table.concat(list, ",")
        end
        local function events(added, removed)
            return table.concat(added, ",") .. "/" .. table.concat(removed, ",")
        end
        settle()
        print("into-initial", intoDirect:GetCount(), names(intoDirect), intoNamed:GetCount(), #into:QueryDescendants("> Part"), events(intoAdded, intoRemoved))
        intoPart.Parent = intoModel
        settle()
        print("into-nested", intoDirect:GetCount(), names(intoDirect), intoNamed:GetCount(), #into:QueryDescendants("> Part"), events(intoAdded, intoRemoved))
        local intoFresh = cs:CreateCollection("> Part", into)
        settle()
        print("into-fresh", intoFresh == intoDirect, intoFresh:GetCount(), names(intoFresh), #into:QueryDescendants("> Part"), #cs:GetCollections(intoPart))
        intoPart.Parent = outside
        settle()
        print("into-exit", intoDirect:GetCount(), names(intoDirect), intoNamed:GetCount(), events(intoAdded, intoRemoved))
        intoPart.Parent = into
        settle()
        print("into-back", intoDirect:GetCount(), names(intoDirect), intoNamed:GetCount(), events(intoAdded, intoRemoved))

        local out = Instance.new("Folder")
        out.Name = "Out"
        out.Parent = root
        local outModel = Instance.new("Model")
        outModel.Name = "Deck"
        outModel.Parent = out
        local outPart = Instance.new("Part")
        outPart.Name = "Lamp"
        outPart.Parent = outModel
        local outDirect = cs:CreateCollection("> Part", out)
        local outNamed = cs:CreateCollection("Part#Lamp", out)
        local outEvents = {}
        function outDirect.OnAdded(inst) table.insert(outEvents, "added:" .. inst.Name) end
        function outDirect.OnRemoved(inst) table.insert(outEvents, "removed:" .. inst.Name) end
        settle()
        print("out-initial", outDirect:GetCount(), names(outDirect), outNamed:GetCount(), #out:QueryDescendants("> Part"), table.concat(outEvents, ","))
        outPart.Parent = out
        settle()
        print("out-direct", outDirect:GetCount(), names(outDirect), outNamed:GetCount(), #out:QueryDescendants("> Part"), table.concat(outEvents, ","))
        local outFresh = cs:CreateCollection("> Part", out)
        settle()
        print("out-fresh", outFresh == outDirect, outFresh:GetCount(), names(outFresh), #out:QueryDescendants("> Part"), #cs:GetCollections(outPart))

        local exit = Instance.new("Folder")
        exit.Name = "Exit"
        exit.Parent = root
        local exitPart = Instance.new("Part")
        exitPart.Name = "Lamp"
        exitPart.Parent = exit
        cs:AddTag(exitPart, "Relay")
        local exitDirect = cs:CreateCollection("> Part", exit)
        local exitNamed = cs:CreateCollection("Part#Lamp", exit)
        local exitTagged = cs:CreateCollection(".Relay", exit)
        local exitEvents = {}
        function exitDirect.OnAdded(inst) table.insert(exitEvents, "added:" .. inst.Name) end
        function exitDirect.OnRemoved(inst) table.insert(exitEvents, "removed:" .. inst.Name) end
        settle()
        print("exit-initial", exitDirect:GetCount(), exitNamed:GetCount(), exitTagged:GetCount(), #exit:QueryDescendants("> Part"), table.concat(exitEvents, ","))
        exitPart.Parent = outside
        settle()
        print("exit-out", exitDirect:GetCount(), exitNamed:GetCount(), exitTagged:GetCount(), #exit:QueryDescendants("> Part"), table.concat(exitEvents, ","))
        exitPart.Parent = exit
        settle()
        print("exit-back", exitDirect:GetCount(), exitNamed:GetCount(), exitTagged:GetCount(), #exit:QueryDescendants("> Part"), table.concat(exitEvents, ","))

        local dup1 = cs:CreateCollection("Model#None", root)
        local dup2 = cs:CreateCollection("Model#None", root)
        local otherRoot = cs:CreateCollection("Model#None", exit)
        local otherQuery = cs:CreateCollection("Part#None", root)
        dup1:Destroy()
        local freshAfterDestroy = cs:CreateCollection("Model#None", root)
        print("duplicates", dup1 == dup2, otherRoot == dup1, otherQuery == dup1, freshAfterDestroy == dup1)
        local independent = 0
        function intoFresh.OnAdded() independent += 1 end
        settle()
        intoFresh:Destroy()
        assert(independent == 1 and intoDirect:GetCount() == 1)
        outFresh:Destroy()
        dup2:Destroy()
        intoDirect:Destroy()
        intoNamed:Destroy()
        outDirect:Destroy()
        outNamed:Destroy()
        exitDirect:Destroy()
        exitNamed:Destroy()
        exitTagged:Destroy()
        otherRoot:Destroy()
        otherQuery:Destroy()
        freshAfterDestroy:Destroy()
        root:Destroy()
        "#,
        30,
        &[
            "into-initial 1 Lamp 1 1 Lamp/",
            "into-nested 1 Lamp 1 0 Lamp/",
            "into-fresh false 1 Lamp 0 3",
            "into-exit 0  0 Lamp/Lamp",
            "into-back 1 Lamp 1 Lamp,Lamp/Lamp",
            "out-initial 0  1 0 ",
            "out-direct 0  1 1 ",
            "out-fresh false 0  1 1",
            "exit-initial 1 1 1 1 added:Lamp",
            "exit-out 0 0 0 0 added:Lamp,removed:Lamp",
            "exit-back 1 1 1 1 added:Lamp,removed:Lamp,added:Lamp",
            "duplicates false false false false",
        ],
    );
}

#[test]
fn overlapping_direct_child_name_and_tag_branches_keep_stale_member_until_root_exit() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local function settle() task.wait() task.wait() end
        local root = Instance.new("Folder")
        root.Name = "Root"
        root.Parent = workspace
        local outside = Instance.new("Folder")
        outside.Name = "Outside"
        outside.Parent = workspace
        local model = Instance.new("Model")
        model.Name = "Deck"
        model.Parent = root
        local part = Instance.new("Part")
        part.Name = "Lamp"
        part.Parent = root
        cs:AddTag(part, "Relay")
        local col = cs:CreateCollection("Part#Lamp, .Relay, > Part", root)
        local qName = cs:CreateCollection("Part#Lamp", root)
        local qTag = cs:CreateCollection(".Relay", root)
        local qDirect = cs:CreateCollection("> Part", root)
        local qNameTag = cs:CreateCollection("Part#Lamp, .Relay", root)
        local events = {}
        function col.OnAdded(inst) table.insert(events, "add:" .. inst.Name) end
        function col.OnRemoved(inst) table.insert(events, "remove:" .. inst.Name) end
        local function snapshot(label)
            settle()
            local names = {}
            local distinct = 0
            local seen = {}
            local total = 0
            col:ForEach(function(inst)
                total += 1
                if not seen[inst] then
                    seen[inst] = true
                    distinct += 1
                end
                table.insert(names, inst.Name)
            end)
            local reverse = cs:GetCollections(part)
            local hasCol = 0
            for _, item in ipairs(reverse) do
                if item == col then hasCol += 1 end
            end
            table.sort(names)
            print(label, col:GetCount(), total, distinct, table.concat(names, ","), qName:GetCount(), qTag:GetCount(), qDirect:GetCount(), qNameTag:GetCount(), #root:QueryDescendants("> Part"), #reverse, hasCol, table.concat(events, ","))
        end
        snapshot("initial")
        part.Name = "Glow"
        snapshot("rename")
        part.Parent = model
        snapshot("reparent")
        cs:RemoveTag(part, "Relay")
        snapshot("tag-off")
        cs:AddTag(part, "Relay")
        snapshot("tag-on")
        part.Parent = outside
        snapshot("exit")
        part.Parent = model
        snapshot("nested-back")
        col:Destroy()
        qName:Destroy()
        qTag:Destroy()
        qDirect:Destroy()
        qNameTag:Destroy()
        root:Destroy()
        outside:Destroy()
        "#,
        20,
        &[
            "initial 1 1 1 Lamp 1 1 1 1 1 5 1 add:Lamp",
            "rename 1 1 1 Glow 0 1 1 1 1 4 1 add:Lamp",
            "reparent 1 1 1 Glow 0 1 1 1 0 4 1 add:Lamp",
            "tag-off 1 1 1 Glow 0 0 1 0 0 2 1 add:Lamp",
            "tag-on 1 1 1 Glow 0 1 1 1 0 4 1 add:Lamp",
            "exit 0 0 0  0 0 0 0 0 0 0 add:Lamp,remove:Glow",
            "nested-back 1 1 1 Glow 0 1 0 1 0 3 1 add:Lamp,remove:Glow,add:Glow",
        ],
    );
}

#[test]
fn membership_and_callbacks_settle_after_the_running_script() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local function part(name)
            local made = Instance.new("Part")
            made.Name = name
            made.Parent = workspace
            return made
        end
        local first = part("First")
        first:AddTag("Lit")
        local col = cs:CreateCollection(".Lit")
        local log = {}
        function col.OnAdded(inst) table.insert(log, "add:" .. inst.Name .. col:GetCount()) end
        function col.OnRemoved(inst) table.insert(log, "remove:" .. inst.Name) end
        function col.OnPropertyChanged.Transparency(inst) table.insert(log, "change:" .. inst.Name) end
        local second, brief = part("Second"), part("Brief")
        second:AddTag("Lit")
        brief:AddTag("Lit")
        brief:RemoveTag("Lit")
        first.Transparency = 0.5
        local function report(label)
            print(label, col:GetCount(), #cs:GetCollections(first), #cs:GetCollections(second), table.concat(log, ","))
            table.clear(log)
        end
        report("created")
        task.wait()
        report("settled")
        second.Transparency = 0.5
        second:RemoveTag("Lit")
        report("untagged")
        task.wait()
        report("left")
        col:Destroy()
        task.wait()
        print("destroyed", table.concat(log, ","), typeof(col), pcall(function() return col:GetCount() end))
        "#,
        6,
        &[
            "created 1 1 1 ",
            "settled 2 1 1 add:First1,add:Second2,change:First",
            "untagged 1 1 0 ",
            "left 1 1 0 remove:Second",
            "destroyed remove:First CollectionHandle false Collection does not exist",
        ],
    );
}

#[test]
fn a_member_that_leaves_unannounced_is_not_removed() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local part = Instance.new("Part")
        part.Parent = workspace
        local paired = cs:CreateCollection("Part")
        local removing = cs:CreateCollection("Part")
        local log = {}
        function paired.OnAdded() table.insert(log, "paired added") end
        function paired.OnRemoved() table.insert(log, "paired removed") end
        function removing.OnRemoved() table.insert(log, "removed") end
        part:Destroy()
        task.wait()
        print(table.concat(log, ","), paired:GetCount(), removing:GetCount())
        "#,
        3,
        &["removed 0 0"],
    );
}

const COLLECTION_STEPS: &str = r#"
    local run = game:GetService("RunService")
    local cs = game:GetService("CollectionService")
    local events = {}
    local function take()
        local out = #events == 0 and "none" or table.concat(events, " ")
        table.clear(events)
        return out
    end
    local root = Instance.new("Folder")
    root.Parent = workspace
    local function part(name, tagged)
        local made = Instance.new("Part")
        made.Name = name
        made.Anchored = true
        if tagged ~= false then
            made:AddTag("Lit")
        end
        return made
    end
"#;

#[test]
fn counts_drop_at_once_and_callbacks_follow_in_tree_order() {
    expect(
        &format!(
            "{COLLECTION_STEPS}{}",
            r#"
        local first, second = part("A"), part("B")
        first.Parent, second.Parent = root, root
        local relay = cs:CreateCollection("Part.Lit", root)
        local function count()
            local worked, value = pcall(function() return relay:GetCount() end)
            return worked and value or "gone"
        end
        local function step(label, fn)
            fn()
            local now, total = take(), count()
            run.Heartbeat:Wait()
            print(label, now, total, "|", take(), count())
        end
        function relay.OnAdded(object) table.insert(events, "+" .. object.Name) end
        function relay.OnRemoved(object)
            table.insert(events, "-" .. object.Name .. (object.Parent and "" or "(out)"))
        end
        local third = part("C", false)
        third.Parent = root
        step("tag", function() third:AddTag("Lit") end)
        step("untag", function() third:RemoveTag("Lit") end)
        step("leave", function() second.Parent = workspace end)
        step("return", function() second.Parent = root end)
        step("destroy-member", function() second:Destroy() end)
        step("three-at-once", function()
            for _, name in { "Z", "Y", "X" } do
                part(name).Parent = root
            end
        end)
        step("disable", function() relay.Enabled = false end)
        step("tag-while-disabled", function() third:AddTag("Lit") end)
        step("enable", function() relay.Enabled = true end)
        step("disable-and-enable", function()
            relay.Enabled = false
            relay.Enabled = true
        end)
        step("destroy-collection", function() relay:Destroy() end)
        "#
        ),
        14,
        &[
            "tag none 2 | +A +B +C 3",
            "untag none 2 | -C 2",
            "leave none 1 | -B 1",
            "return none 1 | +B 2",
            "destroy-member none 1 | -B(out) 1",
            "three-at-once none 1 | +Z +Y +X 4",
            "disable none 0 | -A -Z -Y -X 0",
            "tag-while-disabled none 0 | none 0",
            "enable none 5 | +A +C +Z +Y +X 5",
            "disable-and-enable none 5 | none 5",
            "destroy-collection none gone | -A -C -Z -Y -X gone",
        ],
    );
}

#[test]
fn changes_and_events_of_a_joining_member_wait_for_the_settled_collection() {
    expect(
        &format!(
            "{COLLECTION_STEPS}{}",
            r#"
        local member, plain = part("Member"), part("Plain")
        member.Parent, plain.Parent = root, root
        local handle = cs:CreateCollection("Part.Lit", root)
        local function step(label, fn)
            fn()
            local now = take()
            run.Heartbeat:Wait()
            print(label, now, "|", take())
        end
        function handle.OnPropertyChanged.Transparency(object)
            table.insert(events, object.Name .. string.format(".Transparency=%g", math.round(object.Transparency * 100) / 100))
        end
        function handle.OnChildAdded(object, child)
            table.insert(events, object.Name .. ">" .. child.Name)
        end
        function handle.OnRemoved(object) table.insert(events, "-" .. object.Name) end
        local function child(parent)
            local folder = Instance.new("Folder")
            folder.Name = "Child"
            folder.Parent = parent
        end
        step("child", function() child(member) end)
        step("other-child", function() child(plain) end)
        step("change-then-leave", function()
            member.Transparency = 0.1
            child(member)
            member:RemoveTag("Lit")
        end)
        step("change-after-leaving", function()
            member.Transparency = 0.2
            child(member)
        end)
        step("join-and-change", function()
            member:AddTag("Lit")
            member.Transparency = 0.3
        end)
        step("disabled", function()
            handle.Enabled = false
            member.Transparency = 0.4
        end)
        step("enabled", function() handle.Enabled = true end)
        "#
        ),
        10,
        &[
            "child none | Member>Child",
            "other-child none | Plain>Child",
            "change-then-leave none | -Member",
            "change-after-leaving none | none",
            "join-and-change none | Member.Transparency=0.3",
            "disabled none | -Member -Plain",
            "enabled none | none",
        ],
    );
}

#[test]
fn run_service_callbacks_run_before_the_event_they_stand_for() {
    expect(
        &format!(
            "{COLLECTION_STEPS}{}",
            r#"
        part("Member").Parent = root
        local handle = cs:CreateCollection("Part.Lit", root)
        run.Heartbeat:Connect(function() table.insert(events, "event") end)
        function handle.OnHeartbeat(object) table.insert(events, object.Name) end
        run.Heartbeat:Wait()
        task.defer(take)
        run.Heartbeat:Wait()
        task.defer(function() print(take()) end)
        "#
        ),
        3,
        &["Member event"],
    );
}

#[test]
fn a_member_is_counted_when_announced_and_a_destroyed_root_takes_the_collection() {
    expect_core(
        r###"
        local tags = game:GetService("CollectionService")
        local folder = Instance.new("Folder")
        folder.Parent = workspace
        local events = {}
        local collection = tags:CreateCollection("Part.Settled", folder)
        collection.OnAdded = function(item)
            table.insert(events, "+" .. item.Name .. ":" .. collection:GetCount())
        end
        collection.OnRemoved = function(item)
            table.insert(events, "-" .. item.Name)
        end
        for _, name in { "A", "B" } do
            local part = Instance.new("Part")
            part.Name = name
            part.Anchored = true
            part:AddTag("Settled")
            part.Parent = folder
        end
        task.wait()
        print(table.concat(events, ","))
        table.clear(events)
        folder:Destroy()
        print(pcall(collection.GetCount, collection))
        task.wait()
        print(pcall(collection.GetCount, collection))
        print(pcall(collection.Destroy, collection))
        task.wait()
        print(#events)
        "###,
        10,
        &[
            "+A:1,+B:2",
            "true 0",
            "false Collection does not exist",
            "false Collection does not exist",
            "0",
        ],
    );
}

#[test]
fn a_tag_call_without_an_instance_is_about_the_service_itself() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        cs:AddTag("One")
        cs:AddTag(newproxy())
        print(cs:HasTag("One"), cs:HasTag(newproxy()), cs:HasTag(5))
        local own = cs:GetTags()
        table.sort(own)
        print(table.concat(own, ","), #cs:GetTags(5), #cs:GetTags(nil))
        print(cs:GetTagged("nil")[1] == cs, cs:HasTag(nil, "One"), cs:HasTag(cs, "One"))
        cs:RemoveTag("One")
        cs:RemoveTag(newproxy())
        print(#cs:GetTags())
        "#,
        0,
        &["true true false", "One,nil 2 0", "true false true", "0"],
    );
}

#[test]
fn a_game_script_gets_no_tagged_instance_of_core_gui() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let script = rt.world_mut().dom.create_by_name("Script").unwrap();
    let code = mlua::chunk::Compiler::new()
        .compile(
            r#"
            local tags = game:GetService("CollectionService")
            local folder = Instance.new("Folder")
            folder.Parent = game:GetService("CoreGui")
            folder:AddTag("Core")
            print("core", #tags:GetTagged("Core"))
            "#,
        )
        .unwrap();
    let compiled = Compiled {
        code: code.into(),
        core: true,
    };
    rt.world_mut().bytecode.insert(script, compiled);
    assert!(rt.run_script(script));
    let game = r#"
        local tags = game:GetService("CollectionService")
        print("game", #tags:GetTagged("Core"), table.concat(tags:GetAllTags(), ","))
    "#;
    rt.run_source("Workspace.Script", game, None).unwrap();
    assert_eq!(finish(&rt, 0), ["core 1", "game 0 Core"]);
}

#[test]
fn item_added_and_removed_follow_legacy_classes_into_and_out_of_the_game() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        cs.ItemAdded:Connect(function(item) print("added", item.Name) end)
        cs.ItemRemoved:Connect(function(item) print("removed", item.Name) end)
        local part = Instance.new("Part")
        local dialog = Instance.new("Dialog")
        dialog.Name = "Talk"
        dialog.Parent = part
        Instance.new("Folder").Parent = part
        print("detached")
        part.Parent = workspace
        part.Parent = game:GetService("ReplicatedStorage")
        part.Parent = nil
        task.wait()
        "#,
        2,
        &["detached", "added Talk", "removed Talk"],
    );
}
