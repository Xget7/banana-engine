use crate::tests::*;

#[test]
fn procedural_model_generates_contents_and_defaults() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Parent = workspace
        model.Size = Vector3.new(4, 2, 6)
        local generator = Instance.new("ModuleScript")
        generator.Name = "Generator"
        generator.Source = [[
            local Generator = {}
            Generator.Attributes = { Count = 2, Label = "hello", Flag = true }
            function Generator.OnGenerate(parameters, targetContainer)
                parameters:Pause()
                for i = 1, parameters.Attributes.Count do
                    local part = Instance.new("Part")
                    part.Name = "Part" .. i
                    part.Size = parameters.Size
                    part:SetAttribute("Index", i)
                    part.Parent = targetContainer
                end
                targetContainer:SetPrimaryPart(targetContainer:FindFirstChild("Part1"))
            end
            return Generator
        ]]
        generator.Parent = workspace
        model.Generator = generator
        print("before", #model:GetChildren(), model.GenerationError)
        print("wait", model:WaitForGenerationAsync(), model.GenerationError)
        local folder = model:FindFirstChildOfClass("GeneratedFolder")
        print("folder", folder ~= nil, #model:GetChildren(), #folder:GetChildren())
        print("primary", model.PrimaryPart ~= nil, model.PrimaryPart and model.PrimaryPart.Name)
        local first = folder:FindFirstChild("Part1")
        print("part", first.ClassName, first.Size == Vector3.new(4, 2, 6), first:GetAttribute("Index"))
        print("attributes", model:GetAttribute("Count"), model:GetAttribute("Label"), model:GetAttribute("Flag"))
        print("reuse", model:WaitForGenerationAsync(), #folder:GetChildren())
        "###,
        20,
        &[
            "before 0 ",
            "wait true ",
            "folder true 1 2",
            "primary true Part1",
            "part Part true 1",
            "attributes 2 hello true",
            "reuse true 2",
        ],
    );
}

#[test]
fn procedural_model_schedules_generation_on_frame_and_parameter_changes() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Parent = workspace
        model.Name = "Scheduled"
        local generator = Instance.new("ModuleScript")
        generator.Name = "Generator"
        generator.Source = [[
            local Generator = {}
            Generator.Attributes = { Extra = 0 }
            function Generator.OnGenerate(parameters, targetContainer)
                local part = Instance.new("Part")
                part.Name = "Generated" .. tostring(parameters.Attributes.Extra)
                part.Size = parameters.Size
                part.Parent = targetContainer
            end
            return Generator
        ]]
        generator.Parent = workspace
        model.Generator = generator
        print("before", #model:GetChildren())
        task.wait()
        local folder = model:FindFirstChildOfClass("GeneratedFolder")
        print("first", folder ~= nil, folder and folder:FindFirstChild("Generated0") ~= nil, #model.GenerationError)
        model:SetAttribute("Extra", 5)
        task.wait()
        folder = model:FindFirstChildOfClass("GeneratedFolder")
        print("attribute", folder:FindFirstChild("Generated5") ~= nil, #folder:GetChildren())
        model.Size = Vector3.new(2, 3, 4)
        task.wait()
        local part = model:FindFirstChildOfClass("GeneratedFolder"):FindFirstChild("Generated5")
        print("size", part ~= nil, part and part.Size == Vector3.new(2, 3, 4))
        generator.Source = [[
            local Generator = {}
            Generator.Attributes = { Extra = 0, ThrowAnError = false }
            function Generator.OnGenerate(parameters, targetContainer)
                if parameters.Attributes.ThrowAnError then error("boom") end
                local part = Instance.new("Part")
                part.Name = "Regenerated"
                part.Parent = targetContainer
            end
            return Generator
        ]]
        task.wait()
        folder = model:FindFirstChildOfClass("GeneratedFolder")
        print("source", #model.GenerationError, folder:FindFirstChild("Regenerated") ~= nil, #folder:GetChildren())
        "###,
        4,
        &[
            "before 0",
            "first true true 0",
            "attribute true 1",
            "size true true",
            "source 0 true 1",
        ],
    );
}

#[test]
fn procedural_model_force_generation_errors_and_requeue() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Parent = workspace
        model.Name = "Proc"
        local generator = Instance.new("ModuleScript")
        generator.Name = "Generator"
        generator.Source = [[
            local Generator = {}
            Generator.Attributes = { ThrowAnError = false }
            function Generator.OnGenerate(parameters, targetContainer)
                if parameters.Attributes.ThrowAnError then
                    error("boom")
                end
                local part = Instance.new("Part")
                part.Name = "Produced"
                part.Parent = targetContainer
            end
            return Generator
        ]]
        generator.Parent = workspace
        model.Generator = generator
        print("force ok", model:ForceGeneration(), #model.GenerationError)
        local folder = model:FindFirstChildOfClass("GeneratedFolder")
        print("content", folder:FindFirstChild("Produced") ~= nil, #folder:GetChildren())
        model:SetAttribute("ThrowAnError", true)
        print("force fail", model:ForceGeneration(), string.find(model.GenerationError, "boom", 1, true) ~= nil)
        folder = model:FindFirstChildOfClass("GeneratedFolder")
        print("cleared", #folder:GetChildren())
        model:SetAttribute("ThrowAnError", false)
        print("recovered", model:ForceGeneration(), model.GenerationError == "", #model:FindFirstChildOfClass("GeneratedFolder"):GetChildren())

        local manual = Instance.new("ProceduralModel")
        local wrote, err = pcall(function() manual.GenerationError = "custom" end)
        print("manual error", wrote, #manual.GenerationError, typeof(manual.GenerationError), string.find(err, "read only", 1, true) ~= nil)
        print("unparented wait", pcall(function() return manual:WaitForGenerationAsync() end))
        print("unparented force", manual:ForceGeneration())

        manual.Parent = workspace
        manual.Generator = generator
        manual:SetAttribute("ThrowAnError", false)
        print("wait after force", manual:WaitForGenerationAsync(), #manual.GenerationError)

        model.Generator = nil
        local preserved = model:FindFirstChildOfClass("GeneratedFolder")
        print("cleared generator", preserved:FindFirstChild("Produced") ~= nil, model:ForceGeneration())
        "###,
        20,
        &[
            "force ok true 0",
            "content true 1",
            "force fail false true",
            "cleared 14",
            "recovered true true 1",
            "manual error false 0 string true",
            "unparented wait false ProceduralModel outside the DataModel will not generate, can't wait for generation.",
            "unparented force true",
            "wait after force true 0",
            "cleared generator true true",
        ],
    );
}

#[test]
fn procedural_model_force_generation_inside_on_generate_throws() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Parent = workspace
        model.Name = "Inside"
        local generator = Instance.new("ModuleScript")
        generator.Name = "Generator"
        generator.Source = [[
            local Generator = {}
            function Generator.OnGenerate(parameters, targetContainer)
                local part = Instance.new("Part")
                part.Name = "Checked"
                local model = game.Workspace:FindFirstChild("Inside")
                local ok, err = pcall(function() return model:ForceGeneration() end)
                part:SetAttribute("ForceOk", ok)
                part:SetAttribute("ForceErr", tostring(err))
                part.Parent = targetContainer
            end
            return Generator
        ]]
        generator.Parent = workspace
        model.Generator = generator
        print("wait", model:WaitForGenerationAsync())
        local part = model:FindFirstChildOfClass("GeneratedFolder"):FindFirstChild("Checked")
        print("inside", part:GetAttribute("ForceOk"), string.find(tostring(part:GetAttribute("ForceErr")), "inside a generator", 1, true) ~= nil)
        "###,
        20,
        &["wait true", "inside false true"],
    );
}

#[test]
fn procedural_model_generator_failures_and_invalid_generators() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Parent = workspace
        print("not module", model.Generator, pcall(function() model.Generator = Instance.new("Part") end))
        local empty = Instance.new("ModuleScript")
        empty.Name = "Empty"
        empty.Source = "return {}"
        empty.Parent = workspace
        model.Generator = empty
        print("no callback", model:WaitForGenerationAsync(), string.find(model.GenerationError, "OnGenerate", 1, true) ~= nil)
        local bad = Instance.new("ModuleScript")
        bad.Name = "Bad"
        bad.Source = "return { OnGenerate = 5 }"
        bad.Parent = workspace
        model.Generator = bad
        print("bad callback", model:WaitForGenerationAsync(), string.find(model.GenerationError, "OnGenerate", 1, true) ~= nil)
        local syntax = Instance.new("ModuleScript")
        syntax.Name = "Syntax"
        syntax.Source = "return {"
        syntax.Parent = workspace
        model.Generator = syntax
        print("syntax", model:WaitForGenerationAsync(), #model.GenerationError > 0)
        "###,
        20,
        &[
            "not module nil false Expected ModuleScript got Part for ProceduralModel.Generator.",
            "no callback false true",
            "bad callback false true",
            "syntax false true",
        ],
    );
}

#[test]
fn generated_folder_set_primary_part_only_refuses_a_missing_argument() {
    expect(
        r###"
        local folder = Instance.new("GeneratedFolder")
        local part = Instance.new("Part")
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("missing", function() folder:SetPrimaryPart() end)
        report("nil", function() folder:SetPrimaryPart(nil) end)
        report("folder", function() folder:SetPrimaryPart(Instance.new("Folder")) end)
        report("outside", function() folder:SetPrimaryPart(part) end)
        part.Parent = folder
        local count = select("#", folder:SetPrimaryPart(part))
        print("valid", count)
        "###,
        20,
        &[
            "missing false Argument 1 missing or nil",
            "nil true nil",
            "folder true nil",
            "outside true nil",
            "valid 0",
        ],
    );
}

#[test]
fn generated_folder_set_primary_part_follows_regeneration() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Parent = workspace
        local generator = Instance.new("ModuleScript")
        generator.Name = "Generator"
        generator.Source = [[
            local Generator = {}
            Generator.Attributes = { Pick = "B" }
            function Generator.OnGenerate(parameters, targetContainer)
                for _, name in ipairs({"A", "B"}) do
                    local part = Instance.new("Part")
                    part.Name = name
                    part.Parent = targetContainer
                end
                targetContainer:SetPrimaryPart(targetContainer:FindFirstChild("A"))
                targetContainer:SetPrimaryPart(targetContainer:FindFirstChild(parameters.Attributes.Pick))
            end
            return Generator
        ]]
        generator.Parent = workspace
        model.Generator = generator
        print("first", model:WaitForGenerationAsync(), model.PrimaryPart.Name)
        model:SetAttribute("Pick", "A")
        print("second", model:WaitForGenerationAsync(), model.PrimaryPart.Name)
        generator.Source = [[
            local Generator = {}
            function Generator.OnGenerate(parameters, targetContainer)
                local part = Instance.new("Part")
                part.Name = "Only"
                part.Parent = targetContainer
            end
            return Generator
        ]]
        print("third", model:WaitForGenerationAsync(), model.PrimaryPart)
        local folder = model:FindFirstChildOfClass("GeneratedFolder")
        print("folder", #folder:GetChildren(), folder:FindFirstChild("Only") ~= nil)
        "###,
        20,
        &[
            "first true B",
            "second true A",
            "third true nil",
            "folder 1 true",
        ],
    );
}

#[test]
fn generated_folder_set_primary_part_accepts_parts_it_does_not_hold() {
    expect(
        r###"
        local folder = Instance.new("GeneratedFolder")
        local other = Instance.new("GeneratedFolder")
        local part = Instance.new("Part")
        part.Parent = other
        local ok, err = pcall(function() folder:SetPrimaryPart(part) end)
        print("sibling", ok, err)
        local nested = Instance.new("Folder")
        nested.Parent = folder
        part.Parent = nested
        print("nested", select("#", folder:SetPrimaryPart(part)))
        part:Destroy()
        local destroyed, reason = pcall(function() folder:SetPrimaryPart(part) end)
        print("destroyed", destroyed, reason)
        "###,
        20,
        &["sibling true nil", "nested 0", "destroyed true nil"],
    );
}

#[test]
fn generated_folder_primary_part_clears_on_generation_failure() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Parent = workspace
        local generator = Instance.new("ModuleScript")
        generator.Name = "Generator"
        generator.Source = [[
            local Generator = {}
            Generator.Attributes = { Fail = false }
            function Generator.OnGenerate(parameters, targetContainer)
                local part = Instance.new("Part")
                part.Name = "Made"
                part.Parent = targetContainer
                targetContainer:SetPrimaryPart(part)
                if parameters.Attributes.Fail then error("late") end
            end
            return Generator
        ]]
        generator.Parent = workspace
        model.Generator = generator
        print("ok", model:WaitForGenerationAsync(), model.PrimaryPart.Name)
        model:SetAttribute("Fail", true)
        print("fail", model:WaitForGenerationAsync(), model.PrimaryPart, #model.GenerationError > 0)
        local folder = model:FindFirstChildOfClass("GeneratedFolder")
        print("folder", #folder:GetChildren())
        model:SetAttribute("Fail", false)
        print("recovered", model:WaitForGenerationAsync(), model.PrimaryPart.Name)
        "###,
        20,
        &[
            "ok true Made",
            "fail false nil true",
            "folder 14",
            "recovered true Made",
        ],
    );
}

#[test]
fn generated_folder_primary_part_keeps_the_last_part_inside_the_target() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Parent = workspace
        local generator = Instance.new("ModuleScript")
        generator.Name = "Generator"
        generator.Source = [[
            local Generator = {}
            function Generator.OnGenerate(parameters, targetContainer)
                local part = Instance.new("Part")
                part.Name = "Inside"
                part.Parent = targetContainer
                targetContainer:SetPrimaryPart(part)
                targetContainer:SetPrimaryPart(nil)
                targetContainer:SetPrimaryPart(Instance.new("Part"))
                targetContainer:SetPrimaryPart(Instance.new("Folder"))
            end
            return Generator
        ]]
        generator.Parent = workspace
        model.Generator = generator
        print(model:WaitForGenerationAsync(), model.PrimaryPart.Name)
        "###,
        20,
        &["true Inside"],
    );
}

#[test]
fn a_failed_load_or_a_cleared_generator_is_settled_on_a_later_frame() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Parent = workspace
        local blank = Instance.new("ModuleScript")
        blank.Parent = workspace
        model.Generator = blank
        local steps = 0
        local beat = game:GetService("RunService").Heartbeat:Connect(function() steps += 1 end)
        print("load", model:WaitForGenerationAsync(), steps > 0, (string.gsub(model.GenerationError, "\n.*", "")))
        steps = 0
        model.Generator = nil
        print("cleared", model:WaitForGenerationAsync(), steps > 0, model.GenerationError == "")
        beat:Disconnect()
        "###,
        20,
        &[
            "load false true Error loading Generator module",
            "cleared true true true",
        ],
    );
}

#[test]
fn a_generator_keeps_its_module_state_and_refuses_a_nested_force() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Name = "Kept"
        local generator = Instance.new("ModuleScript")
        generator.Source = [[
            local runs = 0
            return {
                Attributes = { Step = 0 },
                OnGenerate = function(parameters, target)
                    runs += 1
                    local ok, message = pcall(function()
                        return workspace.Kept:ForceGeneration()
                    end)
                    local note = Instance.new("Folder")
                    note.Name = runs .. " " .. tostring(ok) .. " " .. string.gsub(message, "^[^%s]+:%d+: ", "")
                    note.Parent = target
                end,
            }
        ]]
        generator.Parent = workspace
        model.Generator = generator
        model.Parent = workspace
        model:WaitForGenerationAsync()
        model:SetAttribute("Step", 1)
        model:WaitForGenerationAsync()
        print(model:FindFirstChildOfClass("GeneratedFolder"):GetChildren()[1].Name)
        "###,
        20,
        &["2 false ForceGeneration cannot be called inside a generator"],
    );
}

#[test]
fn waiting_with_nothing_pending_succeeds_after_a_failed_generation() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Parent = workspace
        local blank = Instance.new("ModuleScript")
        blank.Parent = workspace
        model.Generator = blank
        print(model:WaitForGenerationAsync())
        model.Size = model.Size
        print(model:WaitForGenerationAsync(), model.GenerationError)
        print(model:FindFirstChildOfClass("GeneratedFolder").Name)
        "###,
        20,
        &["false", "true Error loading Generator module", "Generated"],
    );
}

#[test]
fn a_failed_generation_leaves_studios_placeholder_scaled_to_the_model() {
    expect_core(
        r###"
        local model = Instance.new("ProceduralModel")
        model.Size = Vector3.new(8, 4, 2)
        model:PivotTo(CFrame.new(0, 500, 0))
        local blank = Instance.new("ModuleScript")
        blank.Parent = workspace
        model.Parent = workspace
        model.Generator = blank
        model:WaitForGenerationAsync()
        local folder = model:FindFirstChildOfClass("GeneratedFolder")
        local parts = folder:GetChildren()
        local function row(part)
            print(part.Name, part.ClassName, tostring(part.Size), tostring(part.Position), part.Transparency, part.Anchored, part.CanCollide, part.CanQuery, part.Material.Name)
        end
        for _, index in { 1, 2, 6, 10, 14 } do
            row(parts[index])
        end
        print(tostring(parts[1].Color))
        print(tostring(parts[14].MeshSize), tostring(parts[14].CFrame))
        for _, size in { Vector3.new(1, 1, 1), Vector3.new(12, 12, 12), Vector3.new(4, 40, 4) } do
            model.Size = size
            model:WaitForGenerationAsync()
            parts = folder:GetChildren()
            print(#parts, tostring(parts[1].Size), tostring(parts[2].Size), tostring(parts[14].Size))
        end
        "###,
        20,
        &[
            "Part Part 7.5, 3.5, 1.5 0, 500, 0 0.800000011920929 true false true SmoothPlastic",
            "Part Part 0.5, 4, 0.5 -3.75, 500, -0.75 0 true false true SmoothPlastic",
            "Part Part 7, 0.5, 0.5 0, 498.25, -0.75 0 true false true SmoothPlastic",
            "Part Part 0.5, 0.5, 1 -3.75, 498.25, 0 0 true false true SmoothPlastic",
            "OOF! MeshPart 3.2365171909332275, 0.0636688843369484, 1.0196651220321655 0, 500, 0 0 true false true SmoothPlastic",
            "0.898039, 0, 0",
            "1.4950000047683716, 0.10000000149011612, 0.47099998593330383 0, 500, 0, 1, -0, 0, 0, -4.37113883e-08, 1, 0, -1, -4.37113883e-08",
            "14 0.75, 0.75, 0.75 0.25, 1, 0.25 0.009518497623503208, 0.0010000000474974513, 0.002998803975060582",
            "14 11, 11, 11 1, 12, 1 9.610161781311035, 0.5791512727737427, 3.0276827812194824",
            "14 3, 39, 3 1, 40, 1 1.9953631162643433, 0.06980022042989731, 0.6286394000053406",
        ],
    );
}
