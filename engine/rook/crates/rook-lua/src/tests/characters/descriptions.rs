//! HumanoidDescription members, against values read in Studio
//! (docs/behavior/characters/rigs.md#emotes).

use crate::tests::*;

#[test]
fn emotes() {
    expect(
        r#"
        local function owned(t)
            local names = {}
            for name in t do table.insert(names, name) end
            table.sort(names)
            for i, name in names do names[i] = name .. "=" .. table.concat(t[name], ",") end
            return "{" .. table.concat(names, " ") .. "}"
        end
        local function equipped(t)
            local out = {}
            for _, e in t do table.insert(out, e.Slot .. ":" .. e.Name) end
            return "[" .. table.concat(out, " ") .. "]"
        end
        local d = Instance.new("HumanoidDescription")
        print(owned(d:GetEmotes()), equipped(d:GetEquippedEmotes()))
        d.EmotesChanged:Connect(function(e) print("emotes", owned(e)) end)
        d.EquippedEmotesChanged:Connect(function(e) print("equipped", equipped(e)) end)
        d:SetEmotes({["Odd^Name"] = {10, 20}, Wave = {1, 1.5, "7"}, Gone = {}, [5] = {3}})
        d:AddEmote("Wave", 2)
        d:AddEmote("Wave", 2)
        d:RemoveEmote("Nope")
        d:RemoveEmote("5")
        d:SetEquippedEmotes({{Slot = 5, Name = "A"}, "B", {Name = "C"}, {Slot = 2.5, Name = "D"}, "E", {Slot = 2, Name = "F"}})
        print(pcall(function() d:SetEquippedEmotes({x = "a"}) end))
        print(owned(d:Clone():GetEmotes()), equipped(d:Clone():GetEquippedEmotes()))
        "#,
        0,
        &[
            "{} []",
            "emotes {5=3 Odd^Name=10,20 Wave=1}",
            "emotes {5=3 Odd^Name=10,20 Wave=1,2}",
            "emotes {5=3 Odd^Name=10,20 Wave=1,2}",
            "emotes {Odd^Name=10,20 Wave=1,2}",
            "equipped [1:B 2:F 3:D 5:A]",
            "false Unable to cast Dictionary to Array",
            "{Odd^Name=10,20 Wave=1,2} [1:B 2:F 3:D 5:A]",
        ],
    );
}

#[test]
fn emotes_sort_unique_asset_ids_and_preserve_equipped_slots() {
    expect(
        r#"
        local d = Instance.new("HumanoidDescription")
        d:SetEquippedEmotes({"Wave", "Missing", "Wave"})
        d.EmotesChanged:Connect(function(owned)
            print("changed", table.concat(owned.Wave, ","))
        end)
        d:AddEmote("Wave", 40)
        d:AddEmote("Wave", 10)
        d:AddEmote("Wave", 10)
        d:AddEmote("Wave", -1)
        d:SetEmotes({Wave = {100, 5, 100, 40, 0, 5}})
        local clone = d:Clone()
        print("owned", table.concat(clone:GetEmotes().Wave, ","))
        for _, entry in clone:GetEquippedEmotes() do
            print("slot", entry.Slot, entry.Name)
        end
        "#,
        0,
        &[
            "changed 40",
            "changed 10,40",
            "changed 10,40",
            "changed -1,10,40",
            "changed 0,5,40,100",
            "owned 0,5,40,100",
            "slot 1 Wave",
            "slot 2 Missing",
            "slot 3 Wave",
        ],
    );
}

#[test]
fn accessories_list_round_trip_layered_and_rigid_separately() {
    expect(
        r#"
        local d = Instance.new("HumanoidDescription")
        local function show(label, list)
            local out = {}
            for _, a in list do
                table.insert(out, string.format("%s:%d:%s:%s:%s", a.AccessoryType.Name, a.AssetId, a.IsLayered and "L" or "R", tostring(a.Order), a.Puffiness and string.format("%.2f", a.Puffiness) or "nil"))
            end
            print(label, #list, "[" .. table.concat(out, " ") .. "]")
        end
        show("empty", d:GetAccessories(false))
        show("emptyAll", d:GetAccessories(true))
        d:SetAccessories({
            {AssetId = 123, AccessoryType = Enum.AccessoryType.Hat},
            {AssetId = 456, AccessoryType = Enum.AccessoryType.Sweater, Order = 2, Puffiness = 0.5},
            {AssetId = 789, AccessoryType = Enum.AccessoryType.Jacket, Order = 1, IsLayered = true, Puffiness = 0.7},
        }, true)
        show("layered", d:GetAccessories(false))
        show("all", d:GetAccessories(true))
        print("hat", d.HatAccessory)
        d:SetAccessories({
            {AssetId = 321, AccessoryType = Enum.AccessoryType.Hair},
            {AssetId = 654, AccessoryType = Enum.AccessoryType.Pants, Order = 3},
        }, true)
        show("replaced", d:GetAccessories(true))
        print("again", #d:GetAccessories(false), "copy", #d:Clone():GetAccessories(true))
        d:SetAccessories({{AssetId = 55, AccessoryType = Enum.AccessoryType.Face}}, false)
        show("rigidIgnored", d:GetAccessories(true))
        print("ab", pcall(function() return d.AccessoryBlob end))
        print("rw", pcall(function() d.AccessoryBlob = "[]" end))
        print("badGet", pcall(function() return d:GetAccessories("x") end))
        print("badSet", pcall(function() d:SetAccessories("x", true) end))
        "#,
        0,
        &[
            "empty 0 []",
            "emptyAll 0 []",
            "layered 2 [Sweater:456:L:2:0.50 Jacket:789:L:1:0.70]",
            "all 3 [Hat:123:R:nil:nil Sweater:456:L:2:0.50 Jacket:789:L:1:0.70]",
            "hat 123",
            "replaced 2 [Hair:321:R:nil:nil Pants:654:L:3:1.00]",
            "again 1 copy 2",
            "rigidIgnored 1 [Hair:321:R:nil:nil]",
            "ab false AccessoryBlob is not a valid member of HumanoidDescription \"HumanoidDescription\"",
            "rw false AccessoryBlob is not a valid member of HumanoidDescription \"HumanoidDescription\"",
            "badGet false Unable to cast string to bool",
            "badSet false Unable to cast string to Array",
        ],
    );
}

#[test]
fn accessories_reject_bad_inputs_skip_malformed_entries_and_isolate_clones() {
    expect(
        r#"
        local d = Instance.new("HumanoidDescription")
        local function count(list)
            local out = {}
            for _, a in list do
                table.insert(out, string.format("%s:%d:%s:%s", a.AccessoryType.Name, a.AssetId, a.IsLayered and "L" or "R", tostring(a.Order)))
            end
            return "[" .. table.concat(out, " ") .. "]"
        end
        print(pcall(function() d:SetAccessories(nil, true) end))
        print(pcall(function() d:SetAccessories({x = {}}, true) end))
        print(pcall(function() d:SetAccessories({}, "x") end))
        print(pcall(function() d:SetAccessories({}) end))
        print(pcall(function() return d:GetAccessories() end))
        print(pcall(function() return #d:GetAccessories(1) end))
        d:SetAccessories({
            "skip", {AssetId = 0, AccessoryType = Enum.AccessoryType.Hat},
            {AssetId = 5, AccessoryType = Enum.AccessoryType.Hat},
            {AssetId = 5, AccessoryType = Enum.AccessoryType.Hat},
            {AssetId = "6", AccessoryType = "Hair"},
            {AssetId = 7, AccessoryType = 999, Order = 1},
            {AssetId = 8, AccessoryType = Enum.AccessoryType.Shirt, Order = "2", Puffiness = "half"},
            {AssetId = 9, AccessoryType = Enum.AccessoryType.Shirt, Order = 3},
        }, true)
        print("set", d.HatAccessory, d.HairAccessory, count(d:GetAccessories(true)))
        local copy = d:Clone()
        copy:SetAccessories({{AssetId = 10, AccessoryType = Enum.AccessoryType.Waist, Order = 1}}, true)
        print("orig", count(d:GetAccessories(true)))
        print("copy", count(copy:GetAccessories(true)))
        d:SetAccessories({}, true)
        print("cleared", d.HatAccessory == "", count(d:GetAccessories(true)), count(copy:GetAccessories(true)))
        print("defaultRigid", pcall(function() d:SetAccessories({{AssetId = 12, AccessoryType = Enum.AccessoryType.Hat}}) end))
        print("defaultRigid state", d.HatAccessory, count(d:GetAccessories(true)))
        "#,
        0,
        &[
            "false Argument 1 missing or nil",
            "false Unable to cast Dictionary to Array",
            "false Unable to cast string to bool",
            "false Argument 2 missing or nil",
            "false Argument 1 missing or nil",
            "true 0",
            "set 5 6 [Hat:5:R:nil Hair:6:R:nil Shirt:8:L:2 Shirt:9:L:3]",
            "orig [Hat:5:R:nil Hair:6:R:nil Shirt:8:L:2 Shirt:9:L:3]",
            "copy [Waist:10:L:1]",
            "cleared true [] [Waist:10:L:1]",
            "defaultRigid false Argument 2 missing or nil",
            "defaultRigid state  []",
        ],
    );
}

#[test]
fn accessory_description_get_applied_instance_follows_the_applied_description() {
    expect(
        r#"
        local character = Instance.new("Model")
        local head = Instance.new("Part")
        head.Name = "Head"
        head.Parent = character
        local attachment = Instance.new("Attachment")
        attachment.Name = "HatAttachment"
        attachment.Parent = head
        local humanoid = Instance.new("Humanoid")
        humanoid.Parent = character
        character.Parent = workspace

        local function accessory(layered)
            local a = Instance.new("Accessory")
            a.Name = "Cap"
            a.AccessoryType = Enum.AccessoryType.Hair
            local handle = Instance.new(if layered then "MeshPart" else "Part")
            handle.Name = "Handle"
            handle.Parent = a
            local at = Instance.new("Attachment")
            at.Name = "HatAttachment"
            at.Parent = handle
            if layered then
                local wrap = Instance.new("WrapLayer")
                wrap.Parent = handle
            end
            return a
        end

        local desc = Instance.new("HumanoidDescription")
        local ad = Instance.new("AccessoryDescription")
        ad.Name = "HatDesc"
        ad.AccessoryType = Enum.AccessoryType.Hat
        ad.IsLayered = true
        ad.Instance = accessory(false)
        ad.Parent = desc
        print("unapplied", pcall(function() return ad:GetAppliedInstance() end))
        print("orphan", pcall(function() return Instance.new("AccessoryDescription"):GetAppliedInstance() end))

        humanoid:ApplyDescription(desc)
        local applied = humanoid:FindFirstChildOfClass("HumanoidDescription")
        local child = applied:FindFirstChildOfClass("AccessoryDescription")
        local got = child:GetAppliedInstance()
        print("applied", got.ClassName, got.Parent == character, got:IsA("Accessory"), got.AccessoryType.Name, child.IsLayered == false, #humanoid:GetAccessories(), child ~= ad, got ~= ad.Instance)
        print("original", pcall(function() return ad:GetAppliedInstance() end))
        print("attached", got:FindFirstChild("Handle"):FindFirstChild("AccessoryWeld") ~= nil)

        local first = got
        humanoid:ApplyDescription(desc)
        local second = humanoid:FindFirstChildOfClass("HumanoidDescription"):FindFirstChildOfClass("AccessoryDescription"):GetAppliedInstance()
        print("reapply", second == first, first.Parent == character, #humanoid:GetAccessories())
        print("stale", pcall(function() return child:GetAppliedInstance() end))

        local layeredDesc = Instance.new("HumanoidDescription")
        local layeredAd = Instance.new("AccessoryDescription")
        layeredAd.AccessoryType = Enum.AccessoryType.Jacket
        layeredAd.Instance = accessory(true)
        layeredAd.Parent = layeredDesc
        humanoid:ApplyDescription(layeredDesc)
        local layeredChild = humanoid:FindFirstChildOfClass("HumanoidDescription"):FindFirstChildOfClass("AccessoryDescription")
        print("layered", layeredChild.IsLayered, layeredChild:GetAppliedInstance():IsA("Accessory"))

        local bare = Instance.new("HumanoidDescription")
        humanoid:ApplyDescription(bare)
        print("removed", #humanoid:GetAccessories(), pcall(function() return layeredChild:GetAppliedInstance() end))
        "#,
        0,
        &[
            "unapplied false HumanoidDescription is not parented to a Humanoid. Did you call ApplyDescription()?",
            "orphan false AccessoryDescription is not parented to a HumanoidDescription. Did you call ApplyDescription()?",
            "applied Accessory true true Hat true 1 true true",
            "original false HumanoidDescription is not parented to a Humanoid. Did you call ApplyDescription()?",
            "attached true",
            "reapply true true 1",
            "stale false HumanoidDescription is not parented to a Humanoid. Did you call ApplyDescription()?",
            "layered true true",
            "removed 0 false HumanoidDescription is not parented to a Humanoid. Did you call ApplyDescription()?",
        ],
    );
}

#[test]
fn makeup_description_get_applied_instance_returns_one_shared_head_decal() {
    expect(
        r#"
        local character = Instance.new("Model")
        local head = Instance.new("Part")
        head.Name = "Head"
        head.Parent = character
        local humanoid = Instance.new("Humanoid")
        humanoid.Parent = character
        character.Parent = workspace

        local function layer(order, assetId, texture)
            local d = Instance.new("MakeupDescription")
            d.Order = order
            d.AssetId = assetId
            if texture then
                local decal = Instance.new("Decal")
                decal.Texture = texture
                d.Instance = decal
            end
            return d
        end

        local desc = Instance.new("HumanoidDescription")
        local lower = layer(1, 11, "rbxassetid://111")
        local upper = layer(2, 22, "rbxassetid://222")
        lower.Parent = desc
        upper.Parent = desc
        print("unapplied", pcall(function() return lower:GetAppliedInstance() end))

        humanoid:ApplyDescription(desc)
        local applied = humanoid:FindFirstChildOfClass("HumanoidDescription")
        local kids = applied:GetChildren()
        local c1, c2 = kids[1], kids[2]
        local decal1 = c1:GetAppliedInstance()
        local decal2 = c2:GetAppliedInstance()
        print("shared", decal1 == decal2, decal1.ClassName, decal1.Parent == head, decal1.Name, decal1.Texture)
        local first = decal1
        humanoid:ApplyDescription(desc)
        local applied2 = humanoid:FindFirstChildOfClass("HumanoidDescription")
        local second = applied2:GetChildren()[1]:GetAppliedInstance()
        print("reapply", second ~= first, first.Parent == nil, second.Parent == head)
        print("stale", pcall(function() return c1:GetAppliedInstance() end))

        local assetOnly = Instance.new("HumanoidDescription")
        local assetChild = layer(1, 33, nil)
        assetChild.Parent = assetOnly
        humanoid:ApplyDescription(assetOnly)
        local assetApplied = humanoid:FindFirstChildOfClass("HumanoidDescription"):GetChildren()[1]:GetAppliedInstance()
        print("assetOnly", assetApplied.ClassName, assetApplied.Parent == head, assetApplied.Name)

        local empty = Instance.new("HumanoidDescription")
        local emptyChild = layer(1, 0, nil)
        emptyChild.Parent = empty
        humanoid:ApplyDescription(empty)
        print("empty", #humanoid:FindFirstChildOfClass("HumanoidDescription"):GetChildren(), #empty:GetChildren())
        local imageless = Instance.new("HumanoidDescription")
        layer(1, 0, "").Parent = imageless
        humanoid:ApplyDescription(imageless)
        print("imageless", #humanoid:FindFirstChildOfClass("HumanoidDescription"):GetChildren(), #head:GetChildren())
        for _, name in {"Texture", "ColorMap"} do
            local textured = Instance.new("HumanoidDescription")
            local drawn = layer(1, 0, "")
            drawn.Instance[name] = "rbxasset://textures/face.png"
            drawn.Parent = textured
            humanoid:ApplyDescription(textured)
            print(name, #humanoid:FindFirstChildOfClass("HumanoidDescription"):GetChildren(), #head:GetChildren())
        end
        print("orphan", pcall(function() return Instance.new("MakeupDescription"):GetAppliedInstance() end))
        "#,
        0,
        &[
            "unapplied false MakeupDescription is not parented to a Humanoid. Did you call ApplyDescription()?",
            "shared true Decal true Decal rbxassetid://222",
            "reapply true true true",
            "stale false MakeupDescription is not parented to a Humanoid. Did you call ApplyDescription()?",
            "assetOnly Decal true Makeup",
            "empty 0 1",
            "imageless 0 0",
            "Texture 0 0",
            "ColorMap 0 0",
            "orphan false MakeupDescription is not parented to a HumanoidDescription. Did you call ApplyDescription()?",
        ],
    );
}

#[test]
fn a_client_applies_descriptions_only_to_humanoids_it_created() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Setup",
        r#"
        local model = Instance.new("Model")
        model.Name = "Server"
        Instance.new("Humanoid", model)
        model.Parent = workspace
        "#,
        None,
    )
    .unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Local",
        r#"
        local model = Instance.new("Model", workspace)
        local own = Instance.new("Humanoid", model)
        local description = Instance.new("HumanoidDescription")
        print("own", pcall(function() own:ApplyDescription(description) end))
        print("applied", own:FindFirstChildOfClass("HumanoidDescription") ~= nil)
        print("server", pcall(function() workspace.Server.Humanoid:ApplyDescription(description) end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "own true",
            "applied true",
            "server false Humanoid::ApplyDescription() can only be called by the backend server",
        ]
    );
}

#[test]
fn a_reset_puts_a_fresh_accessory_on_and_keeps_it() {
    expect(
        r#"
        local character = Instance.new("Model", workspace)
        local head = Instance.new("Part", character)
        head.Name = "Head"
        local humanoid = Instance.new("Humanoid", character)
        local source = Instance.new("Accessory")
        Instance.new("Part", source).Name = "Handle"
        local description = Instance.new("HumanoidDescription")
        local child = Instance.new("AccessoryDescription", description)
        child.Instance = source
        humanoid:ApplyDescription(description)
        local first = humanoid:GetAccessories()[1]
        humanoid:ApplyDescriptionReset(description)
        local worn = humanoid:GetAccessories()
        print(#worn, worn[1] ~= first, first.Parent)
        "#,
        0,
        &["1 true nil"],
    );
}

#[test]
fn a_description_needs_a_root_on_r15_and_an_unapplied_makeup_layer_has_no_decal() {
    expect(
        r#"
        local model = Instance.new("Model")
        local head = Instance.new("Part")
        head.Name = "Head"
        head.Parent = model
        local humanoid = Instance.new("Humanoid")
        humanoid.RigType = Enum.HumanoidRigType.R15
        humanoid.RequiresNeck = false
        humanoid.Parent = model
        model.Parent = workspace
        local description = Instance.new("HumanoidDescription")
        description.Parent = humanoid
        local layer = Instance.new("MakeupDescription")
        layer.Parent = description
        print(select(2, pcall(function() return layer:GetAppliedInstance() end)))
        print(select(2, pcall(humanoid.ApplyDescriptionAsync, humanoid, description)))
        print(#humanoid:GetAppliedDescription():GetChildren())
        "#,
        0,
        &[
            "MakeupDescription's does not contain a MakeupDecal. Is this Makeup Descriptor parented correctly or did you ApplyDescription()?",
            "Humanoid::ApplyDescription() Humanoid has no HumanoidRootPart",
            "1",
        ],
    );
}

#[test]
fn applying_a_description_fires_applydescriptionfinished_with_the_applied_one_before_returning() {
    expect(
        r#"
        local model = Instance.new("Model")
        local humanoid = Instance.new("Humanoid")
        humanoid.Parent = model
        model.Parent = workspace
        local mine = Instance.new("HumanoidDescription")
        mine.Name = "Mine"
        humanoid.ApplyDescriptionFinished:Connect(function(applied)
            print("fired", applied.Name, applied.Parent == humanoid, applied == mine)
        end)
        for _, method in { "ApplyDescription", "ApplyDescriptionAsync", "ApplyDescriptionReset", "ApplyDescriptionResetAsync" } do
            humanoid[method](humanoid, mine)
            print("returned", method)
        end
        "#,
        0,
        &[
            "fired HumanoidDescription true false",
            "returned ApplyDescription",
            "fired HumanoidDescription true false",
            "returned ApplyDescriptionAsync",
            "fired HumanoidDescription true false",
            "returned ApplyDescriptionReset",
            "fired HumanoidDescription true false",
            "returned ApplyDescriptionResetAsync",
        ],
    );
}
