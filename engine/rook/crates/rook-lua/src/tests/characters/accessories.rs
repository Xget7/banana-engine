//! Humanoid:AddAccessory, GetAccessories and RemoveAccessories on
//! hand-made characters (docs/behavior/characters/looks.md#accessories).

use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::Dom;

/// A character with a Head at (0, 4.5, 0) holding a HatAttachment 0.6 up,
/// and a hat whose Handle's own HatAttachment sits 0.25 below its center.
const CHARACTER_AND_HAT: &str = r#"
    local character = Instance.new("Model")
    local head = Instance.new("Part")
    head.Name = "Head"
    head.Size = Vector3.new(2, 1, 1)
    head.CFrame = CFrame.new(0, 4.5, 0) * CFrame.Angles(0, math.pi / 2, 0)
    head.Parent = character
    local hatAt = Instance.new("Attachment")
    hatAt.Name = "HatAttachment"
    hatAt.Position = Vector3.new(0, 0.6, 0)
    hatAt.Parent = head
    local humanoid = Instance.new("Humanoid")
    humanoid.Parent = character
    character.Parent = workspace

    local hat = Instance.new("Accessory")
    hat.Name = "Cap"
    local handle = Instance.new("Part")
    handle.Name = "Handle"
    handle.Size = Vector3.new(1, 0.5, 1)
    handle.Parent = hat
    local a = Instance.new("Attachment")
    a.Name = "HatAttachment"
    a.Position = Vector3.new(0, -0.25, 0.1)
    a.Parent = handle
    local function near(p, q) return (p - q).Magnitude < 1e-4 end
"#;

#[test]
fn add_accessory_welds_matching_attachments_together() {
    expect(
        &format!(
            "{CHARACTER_AND_HAT}{}",
            r#"
            humanoid:AddAccessory(hat)
            local weld = handle:FindFirstChild("AccessoryWeld")
            print(hat.Parent == character, weld and weld.ClassName)
            print(weld.Part0 == handle, weld.Part1 == head)
            print(near(weld.C0.Position, a.Position), near(weld.C1.Position, hatAt.Position))
            print(near(a.WorldPosition, hatAt.WorldPosition))
            print(near(handle.CFrame.LookVector, head.CFrame.LookVector))
            print(#humanoid:GetAccessories(), humanoid:GetAccessories()[1] == hat)
            "#
        ),
        0,
        &[
            "true Weld",
            "true true",
            "true true",
            "true",
            "true",
            "1 true",
        ],
    );
}

#[test]
fn an_accessory_with_no_matching_attachment_stays_unattached() {
    expect(
        &format!(
            "{CHARACTER_AND_HAT}{}",
            r#"
            a.Name = "WaistBackAttachment"
            humanoid:AddAccessory(hat)
            print(hat.Parent == character, handle:FindFirstChild("AccessoryWeld"))
            "#
        ),
        0,
        &["true nil"],
    );
}

#[test]
fn remove_accessories_destroys_them() {
    expect(
        &format!(
            "{CHARACTER_AND_HAT}{}",
            r#"
            humanoid:AddAccessory(hat)
            humanoid:RemoveAccessories()
            print(#humanoid:GetAccessories(), hat.Parent)
            print(pcall(function() hat.Parent = workspace end))
            "#
        ),
        0,
        &[
            "0 nil",
            "false The Parent property of Cap is locked, current parent: NULL, new parent Workspace",
        ],
    );
}

#[test]
fn an_accessory_without_an_attachment_is_welded_to_the_head_in_workspace() {
    expect(
        r#"
        local function part(name, parent, at)
            local p = Instance.new("Part")
            p.Name, p.Anchored, p.CFrame = name, true, CFrame.new(at)
            p.Parent = parent
            return p
        end
        local model = Instance.new("Model")
        local head = part("Head", model, Vector3.new(0, 604, 0))
        part("HumanoidRootPart", model, Vector3.new(0, 600, 0))
        Instance.new("Humanoid", model).RequiresNeck = false
        local hat = Instance.new("Accessory")
        local handle = part("Handle", hat, Vector3.new(5, 605, 0))
        local function show()
            local weld = head:FindFirstChild("HeadWeld")
            if weld then
                print(weld.ClassName, weld.Part0.Name, weld.Part1.Name, weld.C0.Position, weld.C1 == CFrame.identity)
            else
                print("none")
            end
        end
        hat.Parent = model
        show()
        model.Parent = workspace
        show()
        print(handle.Position)
        hat.Parent = nil
        show()
        hat.Parent = model
        show()
        "#,
        0,
        &[
            "none",
            "Weld Head Handle 0, 0.5, 0 true",
            "5, 605, 0",
            "none",
            "Weld Head Handle 0, 0.5, 0 true",
        ],
    );
}

#[test]
fn the_head_weld_comes_with_add_accessory_and_goes_with_the_cleared_appearance() {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    let player = dom.create_by_name("Player").unwrap();
    dom.set_name(player, "A".to_owned()).unwrap();
    dom.set_parent(player, Some(players)).unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Test",
        r#"
        local model = Instance.new("Model")
        local head = Instance.new("Part")
        head.Name, head.Parent = "Head", model
        local humanoid = Instance.new("Humanoid", model)
        humanoid.RequiresNeck = false
        model.Parent = workspace
        local hat = Instance.new("Accessory")
        local handle = Instance.new("Part")
        handle.Name, handle.Parent = "Handle", hat
        humanoid:AddAccessory(hat)
        print(head:FindFirstChild("HeadWeld") ~= nil)
        local player = game:GetService("Players").A
        player.Character = model
        player:ClearCharacterAppearance()
        print(head:FindFirstChild("HeadWeld") ~= nil)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["true", "false"]);
}

#[test]
fn change_state_takes_no_argument() {
    expect(
        r#"
        local humanoid = Instance.new("Humanoid")
        print(pcall(humanoid.ChangeState, humanoid))
        "#,
        0,
        &["true"],
    );
}

#[test]
fn add_accessory_refuses_a_userdata_that_is_no_accessory() {
    expect(
        r#"
        local humanoid = Instance.new("Humanoid")
        print(select(2, pcall(humanoid.AddAccessory, humanoid, newproxy())))
        "#,
        0,
        &["AddAccessory should be passed a valid Accessory object."],
    );
}
