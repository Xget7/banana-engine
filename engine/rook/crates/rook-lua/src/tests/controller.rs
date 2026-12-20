use crate::tests::*;

#[test]
fn controllers_bind_and_unbind_buttons_and_validate_arguments() {
    expect(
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
        humanoid:BindButton(Enum.Button.Jump, "jump")
        humanoid:BindButton(Enum.Button.Jump, "jump again")
        print(humanoid:GetButton(Enum.Button.Jump), humanoid:GetButton(Enum.Button.Dismount))
        print(#changes)
        humanoid:UnbindButton(Enum.Button.Jump)
        humanoid:UnbindButton(Enum.Button.Jump)
        print(pcall(humanoid.UnbindButton, humanoid, Enum.Button.Jump))
        print(pcall(function() humanoid:BindButton() end))
        print(pcall(function() humanoid:BindButton(Enum.Material.Wood, "x") end))
        print(pcall(function() humanoid:BindButton(Enum.Button.Jump) end))
        print(pcall(function() humanoid:BindButton(Enum.Button.Jump, {}) end))
        print(pcall(function() humanoid:GetButton() end))
        print(pcall(function() humanoid:GetButton(Enum.Material.Wood) end))

        local vehicle = Instance.new("VehicleController")
        vehicle:bindButton(Enum.Button.Dismount, "leave")
        print(vehicle.ClassName, vehicle:getButton(Enum.Button.Dismount))
        vehicle:UnbindButton(Enum.Button.Dismount)
        local part = Instance.new("Part")
        print(pcall(function() part:BindButton(Enum.Button.Jump, "x") end))
        "#,
        0,
        &[
            "ControllerService HumanoidController HumanoidController",
            "true true",
            "false Unable to create an Instance of type \"Controller\"",
            "false false",
            "0",
            "true",
            "false Argument 1 missing or nil",
            "false Unable to cast Material to Button",
            "false Argument 2 missing or nil",
            "false invalid argument #2 to 'BindButton' (string expected, got table)",
            "false Argument 1 missing or nil",
            "false Unable to cast Material to Button",
            "VehicleController false",
            "false BindButton is not a valid member of Part \"Part\"",
        ],
    );
}

#[test]
fn controllers_are_per_instance_and_per_data_model() {
    let first = run(
        r#"
        local service = game:GetService("ControllerService")
        local a = service:FindFirstChildOfClass("HumanoidController")
        local b = Instance.new("HumanoidController")
        a:BindButton(Enum.Button.Jump, "a")
        b:BindButton(Enum.Button.Dismount, "b")
        print(a:GetButton(Enum.Button.Jump), a:GetButton(Enum.Button.Dismount))
        a:Destroy()
        b:Destroy()
        "#,
        0,
    );
    assert_eq!(first, ["false false"]);
    let second = run(
        r#"
        local service = game:GetService("ControllerService")
        local other = service:FindFirstChildOfClass("HumanoidController")
        print(other ~= nil, other:GetButton(Enum.Button.Jump))
        "#,
        0,
    );
    assert_eq!(second, ["true false"]);
}
