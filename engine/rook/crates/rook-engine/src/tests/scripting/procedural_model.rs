use crate::tests::*;

fn add_generator(server: &Server, source: &str) {
    let storage = service(server, "ReplicatedStorage");
    add_under(server, storage, "ModuleScript", "Generator", source);
}

const BLOCKS: &str = r#"
return {
    Attributes = { Count = 2, Fail = false },
    OnGenerate = function(parameters, target)
        if parameters.Attributes.Fail then
            error("generator failed")
        end
        for i = 1, parameters.Attributes.Count do
            local part = Instance.new("Part")
            part.Name = "Block" .. i
            part.Anchored = parameters.Attributes.Count ~= 2
            part.Parent = target
        end
    end,
}
"#;

fn collect(s: &mut Server) {
    for _ in 0..3 {
        s.runtime.lua().gc_collect().unwrap();
        s.run_for(0.1);
    }
}

#[test]
fn replaced_and_cleared_generated_parts_leave_physics() {
    for change in ["\"Count\", 3", "\"Fail\", true"] {
        let mut s = Server::new(&Options::default()).unwrap();
        add_generator(&s, BLOCKS);
        add_script(
            &s,
            "ServerScriptService",
            "Script",
            &format!(
                r#"
                local model = Instance.new("ProceduralModel")
                model.Generator = game:GetService("ReplicatedStorage").Generator
                model.Parent = workspace
                print(model:WaitForGenerationAsync())
                task.wait(0.2)
                model:SetAttribute({change})
                model:WaitForGenerationAsync()
                local ray = workspace:Raycast(Vector3.new(0, 10, 0), Vector3.new(0, -20, 0))
                print(ray and ray.Instance.Name)
                "#
            ),
        );
        s.start();
        s.run_for(0.5);
        collect(&mut s);
        let hit = if change.contains("Fail") {
            "Part"
        } else {
            "Block"
        };
        let out = lines(&s);
        assert_eq!(out[0], "true", "{change}: {out:?}");
        assert!(out[1].starts_with(hit), "{change}: {out:?}");
    }
}

const YIELDS: &str = r#"
task.wait()
return {
    Attributes = { Name = "First", Fail = false },
    OnGenerate = function(parameters, target)
        task.wait(0.1)
        if parameters.Attributes.Fail then
            error("late failure")
        end
        local part = Instance.new("Part")
        part.Name = parameters.Attributes.Name
        part.Anchored = true
        part.Parent = target
        task.wait(0.1)
        workspace:SetAttribute("Finished", (workspace:GetAttribute("Finished") or 0) + 1)
    end,
}
"#;

const MODEL: &str = r#"
local model = Instance.new("ProceduralModel")
model.Generator = game:GetService("ReplicatedStorage").Generator
model.Parent = workspace
local function made()
    local folder = model:FindFirstChildOfClass("GeneratedFolder")
    local part = folder and folder:FindFirstChildOfClass("Part")
    return part and part.Name
end
"#;

fn yielding(script: &str, seconds: f64) -> Vec<String> {
    let mut s = Server::new(&Options::default()).unwrap();
    add_generator(&s, YIELDS);
    add_script(
        &s,
        "ServerScriptService",
        "Script",
        &format!("{MODEL}{script}"),
    );
    s.start();
    s.run_for(seconds);
    collect(&mut s);
    lines(&s)
}

#[test]
fn a_generator_may_yield() {
    let out = yielding(
        r#"
        print(model:WaitForGenerationAsync(), model.GenerationError, made())
        model:SetAttribute("Fail", true)
        print(model:WaitForGenerationAsync(), model.GenerationError:match("late failure"), made())
        model:SetAttribute("Fail", false)
        task.wait(1)
        print(model.GenerationError, made())
        "#,
        3.0,
    );
    assert_eq!(out, ["true  First", "false late failure Part", " First"]);
}

#[test]
fn changing_a_parameter_restarts_a_yielded_generation() {
    let out = yielding(
        r#"
        task.delay(0.15, function() model:SetAttribute("Name", "Second") end)
        print(model:WaitForGenerationAsync(), made(), workspace:GetAttribute("Finished"))
        "#,
        2.0,
    );
    assert_eq!(out, ["true Second 1"]);
}

#[test]
fn leaving_the_data_model_cancels_a_yielded_generation() {
    for leave in ["model.Parent = nil", "model:Destroy()"] {
        let out = yielding(
            &format!(
                r#"
                task.delay(0.15, function() {leave} end)
                print(model:WaitForGenerationAsync())
                task.wait(0.5)
                print(made(), workspace:GetAttribute("Finished"))
                "#
            ),
            2.0,
        );
        assert_eq!(out, ["false", "nil nil"], "{leave}");
    }
}

#[test]
fn forcing_a_yielding_generator_leaves_it_to_the_schedule() {
    let out = yielding(
        r#"
        print(model:ForceGeneration(), made())
        task.wait(1)
        print(model:ForceGeneration(), made(), workspace:GetAttribute("Finished"))
        "#,
        2.0,
    );
    assert_eq!(out, ["false nil", "true First 1"]);
}

#[test]
fn a_cancelled_generator_lets_its_module_load_again() {
    let mut s = Server::new(&Options::default()).unwrap();
    add_generator(&s, "task.wait(0.3)\nreturn { OnGenerate = function() end }");
    add_script(
        &s,
        "ServerScriptService",
        "Script",
        &format!(
            r#"{MODEL}
            task.delay(0.1, function() model:Destroy() end)
            print(model:WaitForGenerationAsync())
            print(type(require(game:GetService("ReplicatedStorage").Generator)))
            "#
        ),
    );
    s.start();
    s.run_for(1.5);
    assert_eq!(lines(&s), ["false", "table"]);
}

#[test]
fn a_client_sees_each_generated_part_once() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_generator(&server, &BLOCKS.replace("Count = 2", "Count = 1"));
    add_script(
        &server,
        "ServerScriptService",
        "Script",
        r#"
        local model = Instance.new("ProceduralModel")
        model.Name = "Generated"
        model.Generator = game:GetService("ReplicatedStorage").Generator
        model.Parent = workspace
        task.wait(1.5)
        model:SetAttribute("Count", 3)
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local model = workspace:WaitForChild("Generated")
        local function count()
            local folders, parts = 0, 0
            for _, inst in model:GetDescendants() do
                folders += inst:IsA("GeneratedFolder") and 1 or 0
                parts += inst:IsA("BasePart") and 1 or 0
            end
            return folders, parts
        end
        task.wait(0.6)
        print(count())
        task.wait(2)
        print(count())
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Viewer", 1).unwrap();
    session.run_for(4.0);
    assert_eq!(lines(session.client(index).unwrap()), ["1 1", "1 3"]);
}
