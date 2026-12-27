use crate::tests::*;

#[test]
fn a_game_script_is_given_no_place_settings_custom_log_or_their_instances() {
    expect(
        r#"
        print(game:GetService("PlaceSettings"), game:GetService("CustomLog"), game:FindService("CustomLog"))
        print(pcall(Instance.new, "CustomLog"))
        local service = game:GetService("AvatarCreationService")
        print(select(2, pcall(service.PrepareAvatarForPreviewAsync, service)))
        print(select(2, pcall(service.PrepareAvatarForPreviewAsync, service, Instance.new("Part"))))
        print(select(2, pcall(service.PrepareAvatarForPreviewAsync, service, Instance.new("Model"))))
        local model = Instance.new("Model")
        Instance.new("Humanoid", model)
        print(select(2, pcall(service.PrepareAvatarForPreviewAsync, service, model)))
        local root = Instance.new("Part", model)
        root.Name = "HumanoidRootPart"
        print(pcall(service.PrepareAvatarForPreviewAsync, service, model))
        print(#model:GetDescendants())
        "#,
        0,
        &[
            "nil nil nil",
            "false The current thread cannot create 'CustomLog' (lacking capability InternalTest)",
            "Argument 1 missing or nil",
            "Argument 1 is invalid: expected 'Model' instance type",
            "AvatarCreationService:PrepareAvatarForPreviewAsync - Humanoid not found in model.",
            "Humanoid has no HumanoidRootPart.",
            "true",
            "2",
        ],
    );
}

#[test]
fn no_studio_test_session_is_running() {
    let source = r#"
        local service = game:GetService("StudioTestService")
        print(service:GetTestArgs())
        print(pcall(function() return service:CanLeaveTest() end))
        print(type(service.ExecutePlayModeAsync))
        print(pcall(function() service:EndTest() end))
        print(pcall(function() service:AddPlayers(2) end))
        print(pcall(function() service:AddPlayers("two") end))
        print(pcall(function() service:EndTest("done") end))
        print(pcall(function() service:LeaveTest() end))
        print(pcall(function() service:ExecutePlayModeAsync(nil) end))
        "#;
    let shared =
        "false The current thread cannot call 'ExecutePlayModeAsync' (lacking capability Plugin)";
    let run = |client: bool| {
        let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.run_source("Workspace.Script", source, None).unwrap();
        finish(&rt, 0)
    };
    assert_eq!(
        run(false),
        [
            "nil",
            "false CanLeaveTest/LeaveTest: can only be called from the client DataModel of a running Studio test session",
            "function",
            "false Argument 1 missing or nil",
            "false StudioTestService:AddPlayers needs an active multiplayer test, and Rook runs none",
            "false Unable to cast string to int",
            "false StudioTestService:EndTest needs a running Studio test session, and Rook runs none",
            "false CanLeaveTest/LeaveTest: can only be called from the client DataModel of a running Studio test session",
            shared,
        ]
    );
    assert_eq!(
        run(true),
        [
            "nil",
            "true false",
            "function",
            "false Argument 1 missing or nil",
            "false AddPlayers: can only be called from the server DataModel of a running Studio test session",
            "false Unable to cast string to int",
            "false EndTest: can only be called from the server DataModel of a running Studio play session",
            "false StudioTestService:LeaveTest needs an active multiplayer test, and Rook runs none",
            shared,
        ]
    );
}

#[test]
fn a_started_studio_test_answers_and_queues_what_the_host_must_do() {
    use crate::{StudioTestRequest, StudioTestRuntime};
    let run = |client: bool, source: &str| {
        let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.begin_studio_test("260").unwrap();
        rt.run_source("Workspace.Script", source, None).unwrap();
        (finish(&rt, 0), rt.take_studio_test_requests())
    };
    let server = run(
        false,
        r##"
        local service = game:GetService("StudioTestService")
        print(typeof(service:GetTestArgs()), service:GetTestArgs())
        print(select("#", service:AddPlayers(1)))
        print(pcall(function() service:AddPlayers(0) end))
        print(pcall(function() service:AddPlayers() end))
        print(pcall(function() service:LeaveTest() end))
        service:EndTest("done")
        "##,
    );
    assert_eq!(
        server,
        (
            [
                "number 260",
                "0",
                "false number of players should be integer between 1 and 8",
                "false Argument 1 missing or nil",
                "false CanLeaveTest/LeaveTest: can only be called from the client DataModel of a running Studio test session",
            ]
            .map(str::to_owned)
            .to_vec(),
            vec![
                StudioTestRequest::AddPlayers(1),
                StudioTestRequest::EndTest(r#""done""#.to_owned()),
            ],
        )
    );
    let client = run(
        true,
        r##"
        local service = game:GetService("StudioTestService")
        print(service:GetTestArgs(), service:CanLeaveTest())
        print(pcall(function() service:EndTest("done") end))
        print(select("#", service:LeaveTest()))
        "##,
    );
    assert_eq!(
        client,
        (
            [
                "260 true",
                "false EndTest: can only be called from the server DataModel of a running Studio play session",
                "0",
            ]
            .map(str::to_owned)
            .to_vec(),
            vec![StudioTestRequest::LeaveTest],
        )
    );
}

#[test]
fn preparing_an_avatar_adds_the_collision_constraints_studio_adds() {
    expect(
        r##"
        local service = game:GetService("AvatarCreationService")
        local function rig(names)
            local model = Instance.new("Model")
            Instance.new("Humanoid", model)
            for _, name in names do
                Instance.new("Part", model).Name = name
            end
            return model
        end
        local function found(model)
            local list = {}
            for _, o in model:GetDescendants() do
                if o:IsA("NoCollisionConstraint") then
                    table.insert(list, `{o.Name} {o.Part0.Name}-{o.Part1.Name} {o.Parent == o.Part0} {o.Enabled}`)
                end
            end
            table.sort(list)
            return list
        end
        local names = { "HumanoidRootPart", "Head", "UpperTorso", "LowerTorso" }
        for _, side in { "Left", "Right" } do
            for _, limb in { "UpperArm", "LowerArm", "Hand", "UpperLeg", "LowerLeg", "Foot" } do
                table.insert(names, side .. limb)
            end
        end
        local full = rig(names)
        print(select("#", service:PrepareAvatarForPreviewAsync(full)), #found(full))
        service:PrepareAvatarForPreviewAsync(full)
        print(#found(full))
        for _, line in found(full) do
            print(line)
        end
        local small = rig({ "HumanoidRootPart", "Head" })
        local mine = Instance.new("NoCollisionConstraint")
        mine.Name, mine.Part0, mine.Part1, mine.Enabled = "HumanoidRootPartNoCollision", small.Head, small.Head, false
        mine.Parent = small.Head
        local other = mine:Clone()
        other.Name, other.Parent = "Mine", small.Head
        service:PrepareAvatarForPreviewAsync(small)
        for _, line in found(small) do
            print(line)
        end
        local folder = rig({ "HumanoidRootPart" })
        Instance.new("Folder", folder).Name = "Head"
        service:PrepareAvatarForPreviewAsync(folder)
        print(#found(folder))
        "##,
        0,
        &[
            "0 19",
            "19",
            "HumanoidRootPartNoCollision Head-HumanoidRootPart true true",
            "HumanoidRootPartNoCollision UpperTorso-HumanoidRootPart true true",
            "LeftFootNoCollision LeftUpperLeg-LeftFoot true true",
            "LeftHandNoCollision LeftUpperArm-LeftHand true true",
            "LeftLowerArmNoCollision UpperTorso-LeftLowerArm true true",
            "LeftLowerLegNoCollision LowerTorso-LeftLowerLeg true true",
            "LeftLowerLegNoCollision UpperTorso-LeftLowerLeg true true",
            "LeftUpperArmNoCollision Head-LeftUpperArm true true",
            "LeftUpperArmNoCollision LowerTorso-LeftUpperArm true true",
            "LeftUpperLegNoCollision UpperTorso-LeftUpperLeg true true",
            "RightFootNoCollision RightUpperLeg-RightFoot true true",
            "RightHandNoCollision RightUpperArm-RightHand true true",
            "RightLowerArmNoCollision UpperTorso-RightLowerArm true true",
            "RightLowerLegNoCollision LowerTorso-RightLowerLeg true true",
            "RightLowerLegNoCollision UpperTorso-RightLowerLeg true true",
            "RightUpperArmNoCollision Head-RightUpperArm true true",
            "RightUpperArmNoCollision LowerTorso-RightUpperArm true true",
            "RightUpperLegNoCollision LeftUpperLeg-RightUpperLeg true true",
            "RightUpperLegNoCollision UpperTorso-RightUpperLeg true true",
            "HumanoidRootPartNoCollision Head-HumanoidRootPart true false",
            "Mine Head-Head true false",
            "0",
        ],
    );
}
