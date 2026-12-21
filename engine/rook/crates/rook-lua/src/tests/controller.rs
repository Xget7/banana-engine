use crate::tests::*;

fn client_output(source: &str) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source("Workspace.LocalScript", source, None)
        .unwrap();
    finish(&rt, 0)
}

#[test]
fn controller_service_is_absent_on_server() {
    expect(
        r#"print(game:GetService("ControllerService") == nil)"#,
        0,
        &["true"],
    );
}

#[test]
fn controllers_bind_and_unbind_buttons_and_validate_arguments() {
    assert_eq!(
        client_output(
            r#"
        local service = game:GetService("ControllerService")
        local humanoid = service:FindFirstChildOfClass("HumanoidController")
        print(service.ClassName, humanoid and humanoid.ClassName, humanoid and humanoid.Name)
        print(humanoid:IsA("Controller"), humanoid:IsA("Instance"))
        print(pcall(function() return Instance.new("Controller") end))

        local changes = {}
        humanoid.ButtonChanged:Connect(function(button)
            table.insert(changes, button.Name)
        end)
        print(pcall(function() return humanoid:GetButton(Enum.Button.Jump) end))
        humanoid:BindButton(Enum.Button.Jump, "jump")
        humanoid:BindButton(Enum.Button.Jump, "jump again")
        print(humanoid:GetButton(Enum.Button.Jump))
        print(pcall(function() return humanoid:GetButton(Enum.Button.Dismount) end))
        print(#changes)
        humanoid:UnbindButton(Enum.Button.Jump)
        humanoid:UnbindButton(Enum.Button.Jump)
        print(pcall(humanoid.UnbindButton, humanoid, Enum.Button.Jump))
        print(pcall(function() return humanoid:GetButton(Enum.Button.Jump) end))
        print(pcall(function() humanoid:BindButton() end))
        print(pcall(function() humanoid:BindButton(Enum.Material.Wood, "x") end))
        print(pcall(function() humanoid:BindButton(Enum.Button.Jump) end))
        print(pcall(function() humanoid:BindButton(Enum.Button.Jump, nil) end))
        print(pcall(function() humanoid:BindButton(Enum.Button.Jump, {}) end))
        print(humanoid:GetButton(Enum.Button.Jump))
        print(pcall(function() humanoid:BindButton(Enum.Button.Jump, 5) end))
        print(humanoid:GetButton(Enum.Button.Jump))
        humanoid:UnbindButton(Enum.Button.Jump)
        print(pcall(function() return humanoid:GetButton(Enum.Button.Jump) end))
        print(pcall(function() humanoid:GetButton() end))
        print(pcall(function() humanoid:GetButton(Enum.Material.Wood) end))

        local vehicle = Instance.new("VehicleController")
        print(pcall(function() return vehicle:GetButton(Enum.Button.Jump) end))
        print(pcall(function() return vehicle:getButton(Enum.Button.Dismount) end))
        vehicle:bindButton(Enum.Button.Dismount, "leave")
        print(vehicle.ClassName, vehicle:getButton(Enum.Button.Dismount))
        vehicle:UnbindButton(Enum.Button.Dismount)
        print(pcall(function() return vehicle:getButton(Enum.Button.Dismount) end))
        local part = Instance.new("Part")
        print(pcall(function() part:BindButton(Enum.Button.Jump, "x") end))
        "#,
        ),
        [
            "ControllerService HumanoidController HumanoidController",
            "true true",
            "false Unable to create an Instance of type \"Controller\"",
            "false Button has not been bound. Call BindButton first.",
            "false",
            "false Button has not been bound. Call BindButton first.",
            "0",
            "true",
            "false Button has not been bound. Call BindButton first.",
            "false Argument 1 missing or nil",
            "false Unable to cast Material to Button",
            "false Argument 2 missing or nil",
            "false Argument 2 missing or nil",
            "true",
            "false",
            "true",
            "false",
            "false Button has not been bound. Call BindButton first.",
            "false Argument 1 missing or nil",
            "false Unable to cast Material to Button",
            "false Button has not been bound. Call BindButton first.",
            "false Button has not been bound. Call BindButton first.",
            "VehicleController false",
            "false Button has not been bound. Call BindButton first.",
            "false BindButton is not a valid member of Part \"Part\"",
        ],
    );
}

#[test]
fn controllers_are_per_instance_and_per_data_model() {
    let first = client_output(
        r#"
        local service = game:GetService("ControllerService")
        local a = service:FindFirstChildOfClass("HumanoidController")
        local b = Instance.new("HumanoidController")
        a:BindButton(Enum.Button.Jump, "a")
        b:BindButton(Enum.Button.Dismount, "b")
        print(a:GetButton(Enum.Button.Jump), pcall(function() return a:GetButton(Enum.Button.Dismount) end))
        print(b:GetButton(Enum.Button.Dismount), pcall(function() return b:GetButton(Enum.Button.Jump) end))
        a:Destroy()
        b:Destroy()
        "#,
    );
    assert_eq!(
        first,
        [
            "false false Button has not been bound. Call BindButton first.",
            "false false Button has not been bound. Call BindButton first.",
        ]
    );
    let second = client_output(
        r#"
        local service = game:GetService("ControllerService")
        local other = service:FindFirstChildOfClass("HumanoidController")
        print(other ~= nil, pcall(function() return other:GetButton(Enum.Button.Jump) end))
        "#,
    );
    assert_eq!(
        second,
        ["true false Button has not been bound. Call BindButton first."]
    );
}
