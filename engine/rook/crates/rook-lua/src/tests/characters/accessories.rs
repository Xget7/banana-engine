//! Humanoid:AddAccessory, GetAccessories and RemoveAccessories on
//! hand-made characters (docs/behavior/characters/looks.md#accessories).

use crate::tests::*;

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
