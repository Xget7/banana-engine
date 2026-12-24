use crate::tests::*;

#[test]
fn a_reference_property_refuses_an_instance_of_another_class() {
    expect(
        r#"
        local folder = Instance.new("Folder")
        local function refuse(class, property)
            local object = Instance.new(class)
            local ok, err = pcall(function() object[property] = folder end)
            print(ok, err, object[property])
        end
        refuse("Motor6D", "Part0")
        refuse("WeldConstraint", "Part1")
        refuse("NoCollisionConstraint", "Part0")
        refuse("Model", "PrimaryPart")
        refuse("HingeConstraint", "Attachment0")
        refuse("Beam", "Attachment1")
        refuse("ControllerManager", "ActiveController")
        refuse("ControllerManager", "GroundSensor")
        refuse("BoxHandleAdornment", "Adornee")
        refuse("SurfaceSelection", "Adornee")
        refuse("StyleLink", "StyleSheet")
        refuse("Sound", "SoundGroup")
        local camera = workspace.CurrentCamera
        print(pcall(function() workspace.CurrentCamera = folder end))
        print(workspace.CurrentCamera == camera)
        "#,
        0,
        &[
            "false Expected BasePart got Folder for Motor6D.Part0. nil",
            "false Expected BasePart got Folder for WeldConstraint.Part1. nil",
            "false Expected BasePart got Folder for NoCollisionConstraint.Part0. nil",
            "false Expected BasePart got Folder for Model.PrimaryPart. nil",
            "false Expected Attachment got Folder for HingeConstraint.Attachment0. nil",
            "false Expected Attachment got Folder for Beam.Attachment1. nil",
            "false Expected ControllerBase got Folder for ControllerManager.ActiveController. nil",
            "false Expected ControllerSensor got Folder for ControllerManager.GroundSensor. nil",
            "false Expected PVInstance got Folder for BoxHandleAdornment.Adornee. nil",
            "false Expected BasePart got Folder for SurfaceSelection.Adornee. nil",
            "false Expected StyleSheet got Folder for StyleLink.StyleSheet. nil",
            "false Expected SoundGroup got Folder for Sound.SoundGroup. nil",
            "false Expected Camera got Folder for Workspace.CurrentCamera.",
            "true",
        ],
    );
}

#[test]
fn a_reference_property_takes_its_class_its_subclasses_and_nil() {
    expect(
        r#"
        local function take(class, property, value)
            local object = Instance.new(class)
            object[property] = value
            local kept = object[property] == value
            object[property] = nil
            print(property, kept, object[property])
        end
        take("Motor6D", "Part0", Instance.new("WedgePart"))
        take("HingeConstraint", "Attachment0", Instance.new("Bone"))
        take("SelectionBox", "Adornee", Instance.new("Model"))
        take("ControllerManager", "ActiveController", Instance.new("GroundController"))
        take("ObjectValue", "Value", Instance.new("Folder"))
        "#,
        0,
        &[
            "Part0 true nil",
            "Attachment0 true nil",
            "Adornee true nil",
            "ActiveController true nil",
            "Value true nil",
        ],
    );
}

#[test]
fn a_part_reports_its_physical_extents_mass_and_resize_limits() {
    expect(
        r#"
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 4, 6)
        part.CFrame = CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0)
        part.Material = Enum.Material.Slate
        print(part.ExtentsSize, part.ExtentsCFrame == part.CFrame)
        print(part.Mass == part:GetMass(), part.CenterOfMass)
        print(part.ResizeIncrement, part.ResizeableFaces)
        print(part.CurrentPhysicalProperties == PhysicalProperties.new(Enum.Material.Slate))
        part.CustomPhysicalProperties = PhysicalProperties.new(2, 0.5, 0.25, 3, 4)
        print(part.CurrentPhysicalProperties == part.CustomPhysicalProperties)
        print(string.format("%.2f", part.SpecificGravity))
        local truss = Instance.new("TrussPart")
        truss.Size = Vector3.new(2, 10, 2)
        print(truss.ResizeIncrement, truss.ResizeableFaces)
        print(pcall(function() part.ExtentsSize = Vector3.one end))
        "#,
        0,
        &[
            "2, 4, 6 true",
            "true 0, 0, 0",
            "1 Right, Top, Back, Left, Bottom, Front",
            "true",
            "true",
            "2.70",
            "2 Top, Bottom",
            "false Unable to assign property ExtentsSize. Property is read only",
        ],
    );
}

#[test]
fn members_that_need_a_capability_scripts_never_hold_are_refused_by_name() {
    expect(
        r#"
        local function report(object, name, value)
            print(select(2, pcall(function() return object[name] end)))
            print(select(2, pcall(function() object[name] = value end)))
        end
        report(workspace, "StreamingMinRadius", 64)
        report(workspace, "NextGenerationPhysicsSolver", 1)
        report(game:GetService("Players"), "BanningEnabled", true)
        local decal = Instance.new("Decal")
        report(decal, "NormalMap", "x")
        report(decal, "NormalMapContent", Content.none)
        report(Instance.new("SurfaceAppearance"), "NormalMap", "x")
        report(workspace, "LuauTypeCheckMode", 1)
        report(Instance.new("Model"), "LevelOfDetail", 1)
        report(Instance.new("VideoFrame"), "MaximumResolution", 1)
        report(workspace, "FallHeightEnabled", false)
        report(game:GetService("Lighting"), "PrioritizeLightingQuality", false)
        report(game:GetService("SoundService"), "DefaultListenerLocation", nil)
        report(game:GetService("Chat"), "LoadDefaultChat", false)
        local rig = Instance.new("HumanoidRigDescription")
        print(select(2, pcall(function() return rig:GetR15JointLabels() end)))
        print(select(2, pcall(function() return game:GetService("RunService"):IsEdit() end)))
        print(select(2, pcall(function() return game:GetService("RunService").Misprediction end)))
        "#,
        0,
        &[
            "The current thread cannot read 'StreamingMinRadius' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot write 'StreamingMinRadius' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot read 'NextGenerationPhysicsSolver' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot write 'NextGenerationPhysicsSolver' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot read 'BanningEnabled' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot write 'BanningEnabled' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot read 'NormalMap' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot write 'NormalMap' (lacking capability PluginOrOpenCloud)",
            "Content{SourceType=None}",
            "The current thread cannot write 'NormalMapContent' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot read 'NormalMap' (lacking capability Plugin)",
            "The current thread cannot write 'NormalMap' (lacking capability Plugin)",
            "The current thread cannot read 'LuauTypeCheckMode' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot write 'LuauTypeCheckMode' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot read 'LevelOfDetail' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot write 'LevelOfDetail' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot read 'MaximumResolution' (lacking capability InternalTest)",
            "The current thread cannot write 'MaximumResolution' (lacking capability InternalTest)",
            "true",
            "The current thread cannot write 'FallHeightEnabled' (lacking capability PluginOrOpenCloud)",
            "false",
            "The current thread cannot write 'PrioritizeLightingQuality' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot read 'DefaultListenerLocation' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot write 'DefaultListenerLocation' (lacking capability PluginOrOpenCloud)",
            "true",
            "The current thread cannot write 'LoadDefaultChat' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot call 'GetR15JointLabels' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot call 'IsEdit' (lacking capability PluginOrOpenCloud)",
            "Signal Misprediction",
        ],
    );
}

#[test]
fn roblox_code_uses_members_behind_a_capability() {
    expect_core(
        r#"
        workspace.FallHeightEnabled = false
        workspace.StreamingMinRadius = 64
        print(workspace.FallHeightEnabled, workspace.StreamingMinRadius)
        "#,
        0,
        &["false 64"],
    );
}

#[test]
fn every_property_behind_a_capability_is_refused_on_every_class_that_has_it() {
    let db = rook_reflection::database();
    let mut cases = Vec::new();
    for (owner, info) in &rook_reflection::members().classes {
        for (property, capabilities) in &info.property_capabilities {
            if info.property_security.contains_key(property) {
                continue;
            }
            for class in db.classes().iter().filter(|c| db.class_is_a(c.name, owner)) {
                for (verb, capability) in ["read", "write"].iter().zip(capabilities) {
                    if let Some(capability) = capability {
                        cases.push(format!(
                            "{{{:?}, {property:?}, {verb:?}, {:?}}}",
                            class.name,
                            capability.name()
                        ));
                    }
                }
            }
        }
    }
    let out = run(
        &format!(
            r#"
            local seen, refused = {{}}, 0
            for _, case in {{{}}} do
                local class, property, verb, capability = table.unpack(case)
                local made, object = pcall(Instance.new, class)
                if not made then
                    made, object = pcall(game.GetService, game, class)
                end
                if made and object then
                    local ok, err = pcall(function()
                        if verb == "read" then
                            return object[property]
                        end
                        object[property] = nil
                    end)
                    local want = `The current thread cannot {{verb}} '{{property}}' (lacking capability {{capability}})`
                    if ok or err ~= want then
                        print(class, property, verb, ok, err)
                    end
                    refused += 1
                    seen[`{{class}}.{{property}} {{verb}}`] = true
                end
            end
            print(refused > 40, seen["MeshPart.RenderFidelity write"], seen["MeshPart.CollisionFidelity write"],
                seen["UnionOperation.RenderFidelity write"], seen["LocalScript.Source write"], seen["Workspace.StreamingEnabled write"])
            "#,
            cases.join(", ")
        ),
        0,
    );
    assert_eq!(out, ["true true true true true true"]);
}

#[test]
fn capabilities_are_an_immutable_set_kept_on_the_instance() {
    expect(
        r#"
        local C = Enum.SecurityCapability
        local folder = Instance.new("Folder")
        print(typeof(folder.Capabilities), folder.Capabilities == SecurityCapabilities.new())
        local set = SecurityCapabilities.new(C.UI, C.Basic, C.Basic)
        print(typeof(set), set:Contains(C.UI), set:Contains(C.UI, C.Audio), set:Contains())
        local more = set:Add(C.Audio, C.UI)
        print(more:Contains(C.UI, C.Audio, C.Basic), set:Contains(C.Audio))
        print(more:Contains(set), set:Contains(more))
        print(more:Remove(set) == SecurityCapabilities.new(C.Audio), more:Remove(C.Chat) == more)
        print(set:Add(SecurityCapabilities.new(C.Audio)) == more)
        local changes = 0
        folder:GetPropertyChangedSignal("Capabilities"):Connect(function() changes += 1 end)
        folder.Capabilities = set
        folder.Capabilities = SecurityCapabilities.new(C.Basic, C.UI)
        print(folder.Capabilities == set, folder:Clone().Capabilities == set)
        task.wait()
        print("changes", changes)
        for _, value in { {}, "Basic", C.Basic, 7 } do
            print(pcall(function() folder.Capabilities = value end))
        end
        print(pcall(function() folder.Capabilities = nil end))
        print(pcall(function() return set.UI end))
        print(pcall(SecurityCapabilities.new, Enum.Material.Wood))
        local held = SecurityCapabilities.fromCurrent()
        print(held:Contains(C.Basic, C.CapabilityControl), held:Contains(C.PluginOrOpenCloud))
        print(pcall(function() return folder.IsInSandbox end))
        "#,
        1,
        &[
            "SecurityCapabilities true",
            "SecurityCapabilities true false true",
            "true false",
            "true false",
            "true true",
            "true",
            "true true",
            "changes 1",
            "false Unable to assign property Capabilities. SecurityCapabilities expected, got table",
            "false Unable to assign property Capabilities. SecurityCapabilities expected, got string",
            "false Unable to assign property Capabilities. SecurityCapabilities expected, got EnumItem",
            "false Unable to assign property Capabilities. SecurityCapabilities expected, got number",
            "false Unable to assign property Capabilities. SecurityCapabilities expected, got nil",
            "false 'UI' is not a valid member of SecurityCapabilities",
            "false Unable to cast Material to SecurityCapability",
            "true false",
            "false IsInSandbox is not a valid member of Folder \"Folder\"",
        ],
    );
}

#[test]
fn fresh_instances_and_services_hold_the_defaults_studio_holds() {
    expect(
        r#"
        local builder = game:GetService("IncrementalPatchBuilder")
        print(string.format("%.2f", builder.BuildDebouncePeriod), builder.SerializePatch)
        print(string.format("%.2f", game:GetService("Selection").SelectionThickness))
        print(Instance.new("SelectionBox").SurfaceColor.Name, Instance.new("SelectionSphere").SurfaceColor.Name)
        print(Instance.new("Sparkles").Color)
        print(game.RunService == game:GetService("RunService"))
        "#,
        0,
        &[
            "0.10 true",
            "0.02",
            "Bright blue Bright blue",
            "1, 1, 1",
            "true",
        ],
    );
}

#[test]
fn a_newproxy_name_or_tag_reads_as_nil() {
    expect(
        r#"
        local bad = newproxy()
        local tags = game:GetService("CollectionService")
        local folder = Instance.new("Folder")
        folder.Parent = workspace
        local function report(call)
            local ok, value = pcall(call)
            print(ok, ok and tostring(value) or (string.gsub(value, "^[^%s]+:%d+: ", "")))
        end
        report(function() return folder:SetAttribute(bad) end)
        report(function() return folder:GetAttributeChangedSignal(bad) end)
        report(function() return folder:GetPropertyChangedSignal(bad) end)
        report(function() return tags:GetInstanceAddedSignal(bad) end)
        report(function() return tags:GetInstanceRemovedSignal(bad) end)
        report(function() folder:AddTag(bad) return #tags:GetTagged(bad) end)
        report(function() return tags:AddTag(bad) end)
        report(function() return tags:RemoveTag(bad) end)
        "#,
        0,
        &[
            "true nil",
            "true Signal nilAttributeChanged",
            "false nil is not a valid property name.",
            "true Signal nilInstanceAdded",
            "true Signal nilInstanceRemoved",
            "true 1",
            "true nil",
            "true nil",
        ],
    );
}

#[test]
fn callbacks_and_close_bindings_answer_as_studio_does() {
    let source = r#"
        local run = game:GetService("RunService")
        local function report(call)
            local ok, message = pcall(call)
            print(ok, ok and "" or (string.gsub(message, "^[^%s]+:%d+: ", "")))
        end
        report(function() Instance.new("BindableFunction").OnInvoke = 5 end)
        game.OnClose = function() end
        report(function() game.OnClose = 5 end)
        report(function() game:BindToClose(newproxy()) end)
        report(function() run:BindToRenderStep() end)
        report(function() run:BindToRenderStep("a") end)
        report(function() run:UnbindFromRenderStep() end)
        "#;
    expect(
        source,
        0,
        &[
            "true ",
            "false OnClose is already set",
            "true ",
            "false Argument 1 missing or nil",
            "false Argument 2 missing or nil",
            "false Argument 1 missing or nil",
        ],
    );
}

#[test]
fn a_fresh_player_gui_follows_the_sensor_in_landscape() {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let gui = dom.create_by_name("PlayerGui").unwrap();
    dom.set_parent(gui, Some(workspace)).unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        "local gui = workspace.PlayerGui print(gui.ScreenOrientation.Name, gui.CurrentScreenOrientation.Name)",
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["LandscapeSensor LandscapeLeft"]);
}

#[test]
fn a_capsule_part_keeps_its_shape_and_counts_as_a_block() {
    expect(
        r#"
        local part = Instance.new("Part")
        part.Shape = Enum.PartType.Capsule
        part.Size = Vector3.new(8, 4, 4)
        part.Anchored = true
        part.Parent = workspace
        local hit = workspace:Raycast(Vector3.new(3.6, 30, 1.8), Vector3.new(0, -60, 0))
        print(part.Shape.Name, part.Size, math.floor(part:GetMass() * 10 + 0.5) / 10, hit.Position.Y)
        "#,
        0,
        &["Capsule 8, 4, 4 89.6 2"],
    );
}

#[test]
fn a_parts_extents_are_the_box_its_shape_fills_and_never_under_a_twentieth_of_a_stud() {
    expect(
        r#"
        for _, case in {
            { "Block", Vector3.new(0.01, 5, 0.03) },
            { "Wedge", Vector3.new(0.06, 0.04, 2) },
            { "Ball", Vector3.new(4, 2, 3) },
            { "Ball", Vector3.new(0.01, 5, 0.03) },
            { "Cylinder", Vector3.new(0.06, 0.04, 2) },
        } do
            local part = Instance.new("Part")
            part.Shape = Enum.PartType[case[1]]
            part.Size = case[2]
            local e = part.ExtentsSize
            print(string.format("%s %g %g %g", case[1], e.X, e.Y, e.Z))
        end
        "#,
        0,
        &[
            "Block 0.05 5 0.05",
            "Wedge 0.06 0.05 2",
            "Ball 2 2 2",
            "Ball 0.05 0.05 0.05",
            "Cylinder 0.06 0.05 0.05",
        ],
    );
}
